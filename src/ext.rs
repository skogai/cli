use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use schemars::JsonSchema;
use serde::Serialize;

use crate::context::SkogaiContext;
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DiscoveredExternal {
    pub name: String,
    pub path: PathBuf,
    pub source: ExternalSource,
    pub shadowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadowed_by: Option<String>,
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
    let mut search_dirs: Vec<(PathBuf, ExternalSource)> = ctx
        .commands_dirs
        .iter()
        .map(|d| (d.path.clone(), ExternalSource::CommandsDir))
        .collect();

    if let Some(raw_path) = path_env {
        for dir in std::env::split_paths(raw_path) {
            if !dir.as_os_str().is_empty() {
                search_dirs.push((dir, ExternalSource::Path));
            }
        }
    }

    let mut winners: HashMap<String, String> = HashMap::new();
    let mut results = Vec::new();
    let mut visited_dirs: Vec<PathBuf> = Vec::new();

    for (dir, source) in search_dirs {
        let canonical = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if visited_dirs.contains(&canonical) {
            continue;
        }
        visited_dirs.push(canonical);

        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        let mut dir_items: Vec<(String, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(file_name) = path.file_name().and_then(OsStr::to_str) else {
                continue;
            };
            let Some(name) = extract_external_name(file_name) else {
                continue;
            };
            if !is_valid_command_name(name) || !is_executable_file(&path) {
                continue;
            }
            dir_items.push((name.to_string(), path));
        }
        dir_items.sort_by(|a, b| a.0.cmp(&b.0));

        for (name, path) in dir_items {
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
                shadowed,
                shadowed_by,
            });
        }
    }

    results
}

#[must_use]
pub fn find_active_external(
    name: &str,
    ctx: &SkogaiContext,
    path_env: Option<&OsStr>,
) -> Option<PathBuf> {
    if !is_valid_command_name(name) || is_builtin_or_reserved(name) {
        return None;
    }
    discover_externals(ctx, path_env)
        .into_iter()
        .find(|cmd| cmd.name == name && !cmd.shadowed)
        .map(|cmd| cmd.path)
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
    let Some(exe) = find_active_external(name, ctx, path_env.as_deref()) else {
        return Err(SkogaiError::Usage(format!(
            "unknown command '{name}' (no executable 'skogai-{name}' found in SKOGAI_COMMANDS or PATH). Run `skogai commands` to list available commands."
        )));
    };

    let mut cmd = Command::new(&exe);
    cmd.args(&args[1..])
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    // Inject resolved SkogAI context variables only when unset in the caller's environment.
    inject_if_unset(&mut cmd, "SKOGAI_LOCAL_DIR", &ctx.local_dir.path);
    inject_if_unset(&mut cmd, "SKOGAI_CONFIG_DIR", &ctx.config_dir.path);
    inject_if_unset(&mut cmd, "SKOGAI_STATE_DIR", &ctx.state_dir.path);
    inject_if_unset(&mut cmd, "SKOGAI_SYSTEM_DIR", &ctx.system_dir.path);
    if let Some(ref hub) = ctx.hub_dir {
        inject_if_unset(&mut cmd, "SKOGAI", &hub.path);
    }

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

    let status = cmd.status().map_err(|e| SkogaiError::io(&exe, e))?;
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

        let found = discover_externals(&ctx, Some(path_dir.as_os_str()));
        assert_eq!(found.len(), 3);

        let local_hello = found
            .iter()
            .find(|c| c.name == "hello" && c.source == ExternalSource::CommandsDir)
            .unwrap();
        assert!(!local_hello.shadowed);

        let path_hello = found
            .iter()
            .find(|c| c.name == "hello" && c.source == ExternalSource::Path)
            .unwrap();
        assert!(path_hello.shadowed);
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
}
