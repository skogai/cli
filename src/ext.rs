use std::collections::{BTreeMap, HashMap};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use schemars::JsonSchema;
use serde::Serialize;

use crate::context::{SkogaiContext, ValueSource};
use crate::error::{ExitStatus, SkogaiError};
use crate::output::{ColorChoice, Output};

/// Names reserved by the CLI that external `skogai-*` commands may never shadow.
pub const RESERVED_COMMANDS: &[&str] = &[
    "usage",
    "manpage",
    "env",
    "doctor",
    "commands",
    "log",
    "events",
    "plugin",
    "module",
    "update",
    "smallhours",
    "help",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExternalSource {
    CommandsDir,
    Path,
}

/// Named discovery layer for an external command or module, ordered nearest-first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModuleLayer {
    Env,
    Local,
    Config,
    System,
    Path,
    Shipped,
}

impl ModuleLayer {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Env => "env",
            Self::Local => "local",
            Self::Config => "config",
            Self::System => "system",
            Self::Path => "path",
            Self::Shipped => "shipped",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DiscoveredExternal {
    pub name: String,
    pub path: PathBuf,
    pub source: ExternalSource,
    pub layer: ModuleLayer,
    /// Directory passed to the module as `SKOGAI_MODULE_DIR`.
    #[serde(skip)]
    pub module_dir: PathBuf,
    pub shadowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadowed_by: Option<String>,
}

/// Core/reserved `SKOGAI_*` environment keys that `skogai.env` files may never set.
const RESERVED_ENV_KEYS: &[&str] = &[
    "SKOGAI_LOCAL_DIR",
    "SKOGAI_CONFIG_DIR",
    "SKOGAI_STATE_DIR",
    "SKOGAI_SYSTEM_DIR",
    "SKOGAI_COMMANDS",
    "SKOGAI_LOG",
    "SKOGAI_JSON",
    "SKOGAI_QUIET",
    "SKOGAI_VERBOSE",
    "SKOGAI_COLOR",
    "SKOGAI_AGENT",
    "SKOGAI_LIB",
    "SKOGAI_MODULE",
    "SKOGAI_MODULE_DIR",
];

/// Validate whether `key` is permitted in a `skogai.env` file.
///
/// Only module-scoped keys matching `^SKOGAI_[A-Z0-9]+_[A-Z0-9_]+$` are allowed, excluding all
/// core/reserved SkogAI variables and anything under `SKOGAI_ARGC_`.
#[must_use]
pub fn is_allowed_env_key(key: &str) -> bool {
    if key.starts_with("SKOGAI_ARGC_") || RESERVED_ENV_KEYS.contains(&key) {
        return false;
    }
    let Some(rest) = key.strip_prefix("SKOGAI_") else {
        return false;
    };
    let Some((module_part, var_part)) = rest.split_once('_') else {
        return false;
    };
    if module_part.is_empty() || var_part.is_empty() {
        return false;
    }
    module_part
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && var_part
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// Parse allowlisted `KEY=VALUE` entries from the contents of a `skogai.env` file.
#[must_use]
pub fn parse_skogai_env(text: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if is_allowed_env_key(key) {
            entries.push((key.to_string(), value.to_string()));
        }
    }
    entries
}

/// Load allowlisted settings from `system`, `config`, and `local` `skogai.env` files.
///
/// Nearest layer wins (`local` > `config` > `system`). Missing or unreadable files are skipped.
#[must_use]
pub fn load_layered_env(ctx: &SkogaiContext) -> BTreeMap<String, String> {
    let mut merged = BTreeMap::new();
    for dir in [
        &ctx.system_dir.path,
        &ctx.config_dir.path,
        &ctx.local_dir.path,
    ] {
        let file = dir.join("skogai.env");
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for (key, value) in parse_skogai_env(&text) {
            merged.insert(key, value);
        }
    }
    merged
}

/// Candidate directories for a shipped resource (`"modules"` or `"lib"`) belonging to `exe`,
/// nearest first. Matches `src/cli/plugin.rs`.
#[must_use]
pub fn shipped_roots_for(exe: &Path, subdir: &str) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = exe.parent() {
        // Release archives (and mise installs) place shipped dirs beside the binary.
        roots.push(dir.join(subdir));
        // scripts/install.sh: <prefix>/bin/skogai and <prefix>/share/skogai/<subdir>.
        if let Some(prefix) = dir.parent() {
            roots.push(prefix.join("share/skogai").join(subdir));
        }
    }
    // A debug build uses the checkout it was built from.
    if cfg!(debug_assertions) {
        roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join(subdir));
    }
    roots
}

fn current_exe_shipped_roots(subdir: &str) -> Vec<PathBuf> {
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    shipped_roots_for(&exe.canonicalize().unwrap_or(exe), subdir)
}

/// Locate the shipped `lib/` directory belonging to `exe`, if present.
#[must_use]
pub fn find_shipped_lib_for(exe: &Path) -> Option<PathBuf> {
    shipped_roots_for(exe, "lib")
        .into_iter()
        .find(|dir| dir.is_dir())
}

/// Locate the shipped `lib/` directory for the running `skogai` binary, if present.
#[must_use]
pub fn find_shipped_lib() -> Option<PathBuf> {
    current_exe_shipped_roots("lib")
        .into_iter()
        .find(|dir| dir.is_dir())
}

/// Validate lowercase single-segment kebab-case command names (`^[a-z][a-z0-9-]*$`).
#[must_use]
pub fn is_valid_command_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[must_use]
pub fn is_builtin_or_reserved(name: &str) -> bool {
    RESERVED_COMMANDS.contains(&name)
}

#[must_use]
pub fn discover_externals(
    ctx: &SkogaiContext,
    path_env: Option<&OsStr>,
) -> Vec<DiscoveredExternal> {
    let shipped = current_exe_shipped_roots("modules");
    discover_externals_with_shipped(ctx, path_env, &shipped)
}

/// Like [`discover_externals`], with explicit `shipped_roots` (for deterministic testing).
#[must_use]
pub fn discover_externals_with_shipped(
    ctx: &SkogaiContext,
    path_env: Option<&OsStr>,
    shipped_roots: &[PathBuf],
) -> Vec<DiscoveredExternal> {
    let mut search_dirs: Vec<(PathBuf, ExternalSource, ModuleLayer)> = ctx
        .commands_dirs
        .iter()
        .filter(|d| d.source == ValueSource::Env)
        .map(|d| {
            (
                d.path.clone(),
                ExternalSource::CommandsDir,
                ModuleLayer::Env,
            )
        })
        .collect();

    search_dirs.push((
        ctx.local_dir.path.join("commands"),
        ExternalSource::CommandsDir,
        ModuleLayer::Local,
    ));
    search_dirs.push((
        ctx.config_dir.path.join("commands"),
        ExternalSource::CommandsDir,
        ModuleLayer::Config,
    ));
    search_dirs.push((
        ctx.system_dir.path.join("commands"),
        ExternalSource::CommandsDir,
        ModuleLayer::System,
    ));

    if let Some(raw_path) = path_env {
        for dir in std::env::split_paths(raw_path) {
            if !dir.as_os_str().is_empty() {
                search_dirs.push((dir, ExternalSource::Path, ModuleLayer::Path));
            }
        }
    }

    for dir in shipped_roots {
        search_dirs.push((
            dir.clone(),
            ExternalSource::CommandsDir,
            ModuleLayer::Shipped,
        ));
    }

    let mut winners: HashMap<String, String> = HashMap::new();
    let mut results = Vec::new();
    let mut visited_dirs: Vec<PathBuf> = Vec::new();

    for (dir, source, layer) in search_dirs {
        let canonical = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if visited_dirs.contains(&canonical) {
            continue;
        }
        visited_dirs.push(canonical);

        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        let allow_folders = layer != ModuleLayer::Path;
        // (name, is_folder, exe_path, module_dir)
        let mut dir_items: Vec<(String, bool, PathBuf, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(file_name) = path.file_name().and_then(OsStr::to_str) else {
                continue;
            };
            if let Some(name) = extract_external_name(file_name) {
                if !is_valid_command_name(name) || !is_executable_file(&path) {
                    continue;
                }
                let sibling = dir.join(name);
                let module_dir = if allow_folders && sibling.is_dir() {
                    sibling
                } else {
                    dir.clone()
                };
                dir_items.push((name.to_string(), false, path, module_dir));
            } else if allow_folders && is_valid_command_name(file_name) && path.is_dir() {
                let Some(exe) = folder_module_entry(&path, file_name) else {
                    continue;
                };
                dir_items.push((file_name.to_string(), true, exe, path));
            }
        }
        dir_items.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        for (name, _is_folder, path, module_dir) in dir_items {
            let (shadowed, shadowed_by) = if is_builtin_or_reserved(&name) {
                (true, Some("builtin".to_string()))
            } else if let Some(prev) = winners.get(&name) {
                (true, Some(prev.clone()))
            } else {
                winners.insert(name.clone(), path.display().to_string());
                (false, None)
            };

            results.push(DiscoveredExternal {
                name,
                path,
                source,
                layer,
                module_dir,
                shadowed,
                shadowed_by,
            });
        }
    }

    results
}

/// Entrypoint executable for a folder module `<dir>/<name>/`: prefers `skogai-<name>` over
/// `argc.sh` when both exist and are executable.
fn folder_module_entry(dir: &Path, name: &str) -> Option<PathBuf> {
    let named = dir.join(format!("skogai-{name}"));
    if is_executable_file(&named) {
        return Some(named);
    }
    let argc_sh = dir.join("argc.sh");
    if is_executable_file(&argc_sh) {
        return Some(argc_sh);
    }
    None
}

#[must_use]
pub fn find_active_external_entry(
    name: &str,
    ctx: &SkogaiContext,
    path_env: Option<&OsStr>,
) -> Option<DiscoveredExternal> {
    if !is_valid_command_name(name) || is_builtin_or_reserved(name) {
        return None;
    }
    discover_externals(ctx, path_env)
        .into_iter()
        .find(|cmd| cmd.name == name && !cmd.shadowed)
}

#[must_use]
pub fn find_active_external(
    name: &str,
    ctx: &SkogaiContext,
    path_env: Option<&OsStr>,
) -> Option<PathBuf> {
    find_active_external_entry(name, ctx, path_env).map(|cmd| cmd.path)
}

/// Inject module identity, `SKOGAI_LIB`, resolved SkogAI paths, and layered `skogai.env`
/// settings onto a child command.
pub(crate) fn apply_module_env(cmd: &mut Command, ext: &DiscoveredExternal, ctx: &SkogaiContext) {
    // Module identity always reflects the invoked module (even across nested `skogai` calls).
    cmd.env("SKOGAI_MODULE", &ext.name);
    cmd.env("SKOGAI_MODULE_DIR", &ext.module_dir);

    if let Some(lib_dir) = find_shipped_lib() {
        inject_if_unset(cmd, "SKOGAI_LIB", &lib_dir);
    }

    // Inject resolved SkogAI context variables only when unset in the caller's environment.
    inject_if_unset(cmd, "SKOGAI_LOCAL_DIR", &ctx.local_dir.path);
    inject_if_unset(cmd, "SKOGAI_CONFIG_DIR", &ctx.config_dir.path);
    inject_if_unset(cmd, "SKOGAI_STATE_DIR", &ctx.state_dir.path);
    inject_if_unset(cmd, "SKOGAI_SYSTEM_DIR", &ctx.system_dir.path);
    if let Some(ref hub) = ctx.hub_dir {
        inject_if_unset(cmd, "SKOGAI", &hub.path);
    }

    // Layered `skogai.env` settings (local > config > system); caller env always wins.
    for (key, value) in load_layered_env(ctx) {
        if std::env::var_os(&key).is_none() {
            cmd.env(key, value);
        }
    }
}

pub fn exec_external(
    args: &[OsString],
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    let Some(raw_name) = args.first() else {
        return Err(SkogaiError::Usage("missing command name".to_string()));
    };
    let Some(name) = raw_name.to_str() else {
        return Err(SkogaiError::Usage(
            "command name is not valid UTF-8".to_string(),
        ));
    };
    if !is_valid_command_name(name) {
        return Err(SkogaiError::Usage(format!(
            "invalid command name '{name}': must match ^[a-z][a-z0-9-]*$. Run `skogai --help` for usage."
        )));
    }

    let path_env = std::env::var_os("PATH");
    let Some(ext) = find_active_external_entry(name, ctx, path_env.as_deref()) else {
        return Err(SkogaiError::Usage(format!(
            "unknown command '{name}' (no executable 'skogai-{name}' found in SKOGAI_COMMANDS or PATH). Run `skogai commands` to list available commands."
        )));
    };

    let mut cmd = Command::new(&ext.path);
    cmd.args(&args[1..])
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    apply_module_env(&mut cmd, &ext, ctx);

    // The global flags skogai took off the command line. Most tools already obey NO_COLOR.
    for (key, value) in output.external_env() {
        match value {
            Some(value) => cmd.env(key, value),
            None => cmd.env_remove(key),
        };
    }
    if output.color == ColorChoice::Never {
        cmd.env("NO_COLOR", "1");
    }

    let status = cmd.status().map_err(|e| SkogaiError::io(&ext.path, e))?;
    Ok(ExitStatus::External(process_exit_code(&status)))
}

fn inject_if_unset(cmd: &mut Command, key: &str, value: &Path) {
    if std::env::var_os(key).is_none_or(|v| v.is_empty()) {
        cmd.env(key, value);
    }
}

pub(crate) fn process_exit_code(status: &std::process::ExitStatus) -> u8 {
    if let Some(code) = status.code() {
        return u8::try_from(code).unwrap_or(1);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return u8::try_from(128 + sig).unwrap_or(1);
        }
    }
    1
}

fn extract_external_name(file_name: &str) -> Option<&str> {
    let rest = file_name.strip_prefix("skogai-")?;
    #[cfg(windows)]
    let rest = rest
        .strip_suffix(".exe")
        .or_else(|| rest.strip_suffix(".cmd"))
        .or_else(|| rest.strip_suffix(".bat"))
        .unwrap_or(rest);
    Some(rest)
}

pub(crate) fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn validates_kebab_case_names() {
        assert!(is_valid_command_name("a"));
        assert!(is_valid_command_name("hello"));
        assert!(is_valid_command_name("foo-bar-2"));
        assert!(!is_valid_command_name(""));
        assert!(!is_valid_command_name("Foo"));
        assert!(!is_valid_command_name("1abc"));
        assert!(!is_valid_command_name("-abc"));
        assert!(!is_valid_command_name("foo_bar"));
        assert!(!is_valid_command_name("foo.bar"));
    }

    #[cfg(unix)]
    #[test]
    fn discovers_with_nearest_wins_and_builtin_shadowing() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempdir().unwrap();
        let local_cmds = tmp.path().join("local/commands");
        let path_dir = tmp.path().join("bin");
        fs::create_dir_all(&local_cmds).unwrap();
        fs::create_dir_all(&path_dir).unwrap();

        let mk_exec = |p: PathBuf| {
            fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        };

        // `hello` exists in both local commands dir and PATH -> local wins.
        mk_exec(local_cmds.join("skogai-hello"));
        mk_exec(path_dir.join("skogai-hello"));
        // `env` matches built-in -> shadowed by builtin.
        mk_exec(local_cmds.join("skogai-env"));
        // Non-executable file -> ignored.
        fs::write(local_cmds.join("skogai-notexec"), "nope").unwrap();
        // Invalid name -> ignored.
        mk_exec(local_cmds.join("skogai-BadName"));

        let ctx = SkogaiContext::discover_with(tmp.path(), |k| match k {
            "SKOGAI_LOCAL_DIR" => Some(tmp.path().join("local").into_os_string()),
            "SKOGAI_CONFIG_DIR" => Some(tmp.path().join("cfg").into_os_string()),
            "SKOGAI_SYSTEM_DIR" => Some(tmp.path().join("sys").into_os_string()),
            _ => None,
        });

        let found = discover_externals_with_shipped(&ctx, Some(path_dir.as_os_str()), &[]);
        assert_eq!(found.len(), 3);

        let local_hello = found
            .iter()
            .find(|c| c.name == "hello" && c.source == ExternalSource::CommandsDir)
            .unwrap();
        assert!(!local_hello.shadowed);
        assert_eq!(local_hello.layer, ModuleLayer::Local);
        assert_eq!(local_hello.module_dir, local_cmds);

        let path_hello = found
            .iter()
            .find(|c| c.name == "hello" && c.source == ExternalSource::Path)
            .unwrap();
        assert!(path_hello.shadowed);
        assert_eq!(path_hello.layer, ModuleLayer::Path);
        assert_eq!(
            path_hello.shadowed_by.as_deref(),
            Some(local_hello.path.to_str().unwrap())
        );

        let shadowed_env = found.iter().find(|c| c.name == "env").unwrap();
        assert!(shadowed_env.shadowed);
        assert_eq!(shadowed_env.shadowed_by.as_deref(), Some("builtin"));

        assert_eq!(
            find_active_external("hello", &ctx, Some(path_dir.as_os_str())),
            Some(local_cmds.join("skogai-hello"))
        );
        assert_eq!(
            find_active_external("env", &ctx, Some(path_dir.as_os_str())),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn discovers_all_layers_nearest_wins_and_dual_module_layouts() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempdir().unwrap();
        let env_dir = tmp.path().join("env_cmds");
        let local_dir = tmp.path().join("local");
        let config_dir = tmp.path().join("cfg");
        let system_dir = tmp.path().join("sys");
        let path_dir = tmp.path().join("bin");
        let shipped_dir = tmp.path().join("shipped");

        for d in [
            &env_dir,
            &local_dir.join("commands"),
            &config_dir.join("commands"),
            &system_dir.join("commands"),
            &path_dir,
            &shipped_dir,
        ] {
            fs::create_dir_all(d).unwrap();
        }

        let mk_exec = |p: PathBuf| {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        };

        // Layer precedence: env > local > config > system > path > shipped.
        mk_exec(env_dir.join("skogai-layered"));
        mk_exec(local_dir.join("commands/skogai-layered"));
        mk_exec(config_dir.join("commands/skogai-layered"));
        mk_exec(system_dir.join("commands/skogai-layered"));
        mk_exec(path_dir.join("skogai-layered"));
        mk_exec(shipped_dir.join("skogai-layered"));

        // Single-file with sibling directory -> SKOGAI_MODULE_DIR is <dir>/<name>.
        mk_exec(local_dir.join("commands/skogai-withdata"));
        fs::create_dir_all(local_dir.join("commands/withdata")).unwrap();

        // Folder module with skogai-<name> AND argc.sh -> prefers skogai-<name>.
        mk_exec(config_dir.join("commands/bothmod/skogai-bothmod"));
        mk_exec(config_dir.join("commands/bothmod/argc.sh"));

        // Folder module with argc.sh only.
        mk_exec(system_dir.join("commands/argcmod/argc.sh"));

        // Non-module subdirectory (e.g. tests/) is ignored.
        fs::create_dir_all(shipped_dir.join("tests")).unwrap();
        fs::write(shipped_dir.join("tests/foo.bats"), "test\n").unwrap();

        // Shipped-only module (single-file and folder).
        mk_exec(shipped_dir.join("skogai-shipfile"));
        mk_exec(shipped_dir.join("shipdir/argc.sh"));

        // Folder module on PATH must NOT be discovered, and sibling dir on PATH is ignored.
        mk_exec(path_dir.join("pathfolder/skogai-pathfolder"));
        mk_exec(path_dir.join("pathfolder2/argc.sh"));
        mk_exec(path_dir.join("skogai-pathwithdir"));
        fs::create_dir_all(path_dir.join("pathwithdir")).unwrap();

        let ctx = SkogaiContext::discover_with(tmp.path(), |k| match k {
            "SKOGAI_COMMANDS" => Some(env_dir.clone().into_os_string()),
            "SKOGAI_LOCAL_DIR" => Some(local_dir.clone().into_os_string()),
            "SKOGAI_CONFIG_DIR" => Some(config_dir.clone().into_os_string()),
            "SKOGAI_SYSTEM_DIR" => Some(system_dir.clone().into_os_string()),
            _ => None,
        });

        let found = discover_externals_with_shipped(
            &ctx,
            Some(path_dir.as_os_str()),
            std::slice::from_ref(&shipped_dir),
        );

        // Verify all 6 layers for `layered` in exact order, with `env` active and rest shadowed.
        let layered: Vec<_> = found.iter().filter(|c| c.name == "layered").collect();
        assert_eq!(
            layered.iter().map(|c| c.layer).collect::<Vec<_>>(),
            vec![
                ModuleLayer::Env,
                ModuleLayer::Local,
                ModuleLayer::Config,
                ModuleLayer::System,
                ModuleLayer::Path,
                ModuleLayer::Shipped,
            ]
        );
        assert!(!layered[0].shadowed);
        assert!(layered[1..].iter().all(|c| c.shadowed));

        // Single-file with sibling dir.
        let withdata = found.iter().find(|c| c.name == "withdata").unwrap();
        assert_eq!(withdata.layer, ModuleLayer::Local);
        assert_eq!(withdata.path, local_dir.join("commands/skogai-withdata"));
        assert_eq!(withdata.module_dir, local_dir.join("commands/withdata"));

        // Folder module preferring skogai-<name> over argc.sh.
        let bothmod = found.iter().find(|c| c.name == "bothmod").unwrap();
        assert_eq!(bothmod.layer, ModuleLayer::Config);
        assert_eq!(
            bothmod.path,
            config_dir.join("commands/bothmod/skogai-bothmod")
        );
        assert_eq!(bothmod.module_dir, config_dir.join("commands/bothmod"));

        // Folder module with argc.sh.
        let argcmod = found.iter().find(|c| c.name == "argcmod").unwrap();
        assert_eq!(argcmod.layer, ModuleLayer::System);
        assert_eq!(argcmod.path, system_dir.join("commands/argcmod/argc.sh"));
        assert_eq!(argcmod.module_dir, system_dir.join("commands/argcmod"));

        // Shipped modules discovered with Shipped layer and CommandsDir source.
        let shipfile = found.iter().find(|c| c.name == "shipfile").unwrap();
        assert_eq!(shipfile.layer, ModuleLayer::Shipped);
        assert_eq!(shipfile.source, ExternalSource::CommandsDir);
        assert_eq!(shipfile.module_dir, shipped_dir);

        let shipdir = found.iter().find(|c| c.name == "shipdir").unwrap();
        assert_eq!(shipdir.layer, ModuleLayer::Shipped);
        assert_eq!(shipdir.path, shipped_dir.join("shipdir/argc.sh"));
        assert_eq!(shipdir.module_dir, shipped_dir.join("shipdir"));

        // Single-file on PATH ignores sibling dir for SKOGAI_MODULE_DIR.
        let pathwithdir = found.iter().find(|c| c.name == "pathwithdir").unwrap();
        assert_eq!(pathwithdir.layer, ModuleLayer::Path);
        assert_eq!(pathwithdir.path, path_dir.join("skogai-pathwithdir"));
        assert_eq!(pathwithdir.module_dir, path_dir);

        // Non-module directories and PATH folder modules ignored.
        assert!(!found.iter().any(|c| c.name == "tests"));
        assert!(!found.iter().any(|c| c.name == "pathfolder"));
        assert!(!found.iter().any(|c| c.name == "pathfolder2"));
    }

    #[test]
    fn env_key_allowlist_and_layered_env_precedence() {
        for ok in [
            "SKOGAI_NOTES_DIR",
            "SKOGAI_MAIL_MAX_ITEMS",
            "SKOGAI_MOD2_OPT_3",
            "SKOGAI_A_B",
        ] {
            assert!(is_allowed_env_key(ok), "expected allowed: {ok}");
        }

        for blocked in [
            "PATH",
            "LD_PRELOAD",
            "HOME",
            "SKOGAI",
            "SKOGAI_SINGLE",
            "SKOGAI__EMPTY",
            "SKOGAI_MOD_",
            "SKOGAI_lower_KEY",
            "SKOGAI_MOD-DASH_KEY",
            "SKOGAI_LOCAL_DIR",
            "SKOGAI_CONFIG_DIR",
            "SKOGAI_STATE_DIR",
            "SKOGAI_SYSTEM_DIR",
            "SKOGAI_COMMANDS",
            "SKOGAI_LOG",
            "SKOGAI_JSON",
            "SKOGAI_QUIET",
            "SKOGAI_VERBOSE",
            "SKOGAI_COLOR",
            "SKOGAI_AGENT",
            "SKOGAI_LIB",
            "SKOGAI_MODULE",
            "SKOGAI_MODULE_DIR",
            "SKOGAI_ARGC_ROOT",
            "SKOGAI_ARGC_FOO_BAR",
        ] {
            assert!(!is_allowed_env_key(blocked), "expected blocked: {blocked}");
        }

        let tmp = tempdir().unwrap();
        let sys = tmp.path().join("sys");
        let cfg = tmp.path().join("cfg");
        let local = tmp.path().join("local");
        for d in [&sys, &cfg, &local] {
            fs::create_dir_all(d).unwrap();
        }
        fs::write(
            sys.join("skogai.env"),
            "# comment\nPATH=/evil\nSKOGAI_COMMANDS=/evil\nSKOGAI_NOTES_A=sys\nSKOGAI_NOTES_B=sys\nSKOGAI_NOTES_C=sys\n",
        )
        .unwrap();
        fs::write(
            cfg.join("skogai.env"),
            "SKOGAI_LOCAL_DIR=/evil\nSKOGAI_NOTES_B=cfg\nSKOGAI_NOTES_C=cfg=with=eq\r\n",
        )
        .unwrap();
        fs::write(
            local.join("skogai.env"),
            "SKOGAI_ARGC_ROOT=/evil\nSKOGAI_LIB=/evil\nSKOGAI_NOTES_C=local\n",
        )
        .unwrap();

        let ctx = SkogaiContext::discover_with(tmp.path(), |k| match k {
            "SKOGAI_SYSTEM_DIR" => Some(sys.clone().into_os_string()),
            "SKOGAI_CONFIG_DIR" => Some(cfg.clone().into_os_string()),
            "SKOGAI_LOCAL_DIR" => Some(local.clone().into_os_string()),
            _ => None,
        });

        let loaded = load_layered_env(&ctx);
        assert_eq!(
            loaded.get("SKOGAI_NOTES_A").map(String::as_str),
            Some("sys")
        );
        assert_eq!(
            loaded.get("SKOGAI_NOTES_B").map(String::as_str),
            Some("cfg")
        );
        assert_eq!(
            loaded.get("SKOGAI_NOTES_C").map(String::as_str),
            Some("local")
        );
        assert_eq!(loaded.len(), 3, "unexpected keys leaked: {loaded:?}");
    }

    #[test]
    fn shipped_roots_match_release_prefix_and_dev_layouts() {
        let tmp = tempdir().unwrap();
        let beside_lib = tmp.path().join("mise/lib");
        let shared_lib = tmp.path().join("usr/share/skogai/lib");
        fs::create_dir_all(&beside_lib).unwrap();
        fs::create_dir_all(&shared_lib).unwrap();

        assert_eq!(
            find_shipped_lib_for(&tmp.path().join("mise/skogai")),
            Some(beside_lib)
        );
        assert_eq!(
            find_shipped_lib_for(&tmp.path().join("usr/bin/skogai")),
            Some(shared_lib)
        );
    }
}
