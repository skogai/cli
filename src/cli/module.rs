//! `skogai module`: make modules, check them, and keep their usage sidecars in step.
//!
//! A module is an extension in a `commands/` directory, in one of two shapes: a folder of
//! executables run by the hub's `module` runner, for plain verbs, or one argc script, for a
//! command with options, validation or completion.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use clap::{Args, Subcommand};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use crate::argc::{self, list, text};
use crate::cli::doctor::find_on_path;
use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::ext::{self, is_builtin_or_reserved, is_executable_file, is_valid_command_name};
use crate::extspec;
use crate::fs::atomic_write;
use crate::output::Output;

#[derive(Debug, Args)]
pub struct ModuleArgs {
    #[command(subcommand)]
    pub command: ModuleCommand,
}

#[derive(Debug, Subcommand)]
pub enum ModuleCommand {
    /// Make a module: a folder of verbs, or with --argc one argc script
    ///
    /// A folder suits plain verbs such as health, test and install. It is copied from
    /// module.template/ beside the `module` runner in a commands/ directory, and a folder that
    /// is already there is kept and only linked. Use --argc for a command that needs options,
    /// validation or completion.
    New(NewArgs),

    /// Check argc modules against what a skogai module has to be
    ///
    /// Finds the mistakes argc accepts silently, and a usage sidecar that no longer matches the
    /// script. The findings are data, so it exits 0 unless --strict is given.
    Check(CheckArgs),

    /// Print the usage spec (KDL) of argc modules, translated from their tags
    ///
    /// With --write it goes into skogai-<name>.usage.kdl, the sidecar that gives the module its
    /// help, effect and completion in skogai.
    Kdl(KdlArgs),
}

#[derive(Debug, Args)]
pub struct NewArgs {
    /// Lowercase letters, digits and dashes
    #[arg(value_name = "NAME")]
    pub name: String,

    /// Write an argc script instead of a folder
    #[arg(long)]
    pub argc: bool,

    /// Directory to make it in [default: beside the runner; with --argc, commands/ in the config dir]
    #[arg(long, value_name = "DIR")]
    pub dir: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Modules by name or path; every active argc module when omitted
    #[arg(value_name = "MODULE")]
    pub modules: Vec<String>,

    /// Exit with code 3 if there is an error
    #[arg(long)]
    pub strict: bool,
}

#[derive(Debug, Args)]
pub struct KdlArgs {
    /// Modules by name or path
    #[arg(value_name = "MODULE", required_unless_present = "all")]
    pub modules: Vec<String>,

    /// Every active argc module
    #[arg(long, conflicts_with = "modules")]
    pub all: bool,

    /// Write the sidecar of each module and print its path
    #[arg(long)]
    pub write: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warn,
}

#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Finding {
    pub module: String,
    pub level: Level,
    pub message: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ModuleCheckReport {
    /// The modules that were checked.
    pub modules: Vec<String>,
    pub findings: Vec<Finding>,
}

struct Module {
    name: String,
    path: PathBuf,
}

fn active_argc_modules(ctx: &SkogaiContext) -> Vec<Module> {
    let path_env = std::env::var_os("PATH");
    ext::discover_externals(ctx, path_env.as_deref())
        .into_iter()
        .filter(|e| !e.shadowed && argc::is_argc_script(&e.path))
        .map(|e| Module {
            name: e.name,
            path: e.path,
        })
        .collect()
}

/// Names of the active argc modules and where they are, for completion.
pub(crate) fn names(ctx: &SkogaiContext) -> Vec<(String, String)> {
    let modules = active_argc_modules(ctx).into_iter();
    modules
        .map(|m| (m.name, m.path.display().to_string()))
        .collect()
}

/// What argc offers for the last of `words`, a whole command line that has `name` in it.
pub(crate) fn complete(ctx: &SkogaiContext, name: &str, words: &[String]) -> Vec<(String, String)> {
    let path_env = std::env::var_os("PATH");
    let Some(path) = ext::find_active_external(name, ctx, path_env.as_deref()) else {
        return Vec::new();
    };
    let start = words.iter().position(|w| w == name).map_or(0, |i| i + 1);
    argc::complete(&path, name, &words[start..]).unwrap_or_default()
}

/// Look up modules by name, or by path when the word has a slash in it.
fn find(modules: &[String], ctx: &SkogaiContext) -> Result<Vec<Module>, SkogaiError> {
    let path_env = std::env::var_os("PATH");
    let find_one = |word: &String| {
        let module = if word.contains('/') {
            let path = PathBuf::from(word);
            if !path.is_file() {
                return Err(SkogaiError::Usage(format!("no such file: {word}")));
            }
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            let name = file.strip_prefix("skogai-").unwrap_or(&file).to_string();
            Module { name, path }
        } else {
            let path = ext::find_active_external(word, ctx, path_env.as_deref())
                .ok_or_else(|| SkogaiError::Usage(format!("no such module: {word}")))?;
            let name = word.clone();
            Module { name, path }
        };
        if argc::is_argc_script(&module.path) {
            Ok(module)
        } else {
            let path = module.path.display();
            Err(SkogaiError::Usage(format!("not an argc script: {path}")))
        }
    };
    modules.iter().map(find_one).collect()
}

fn print(text: &str) -> Result<(), SkogaiError> {
    std::io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(|source| SkogaiError::Io { path: None, source })
}

pub fn run(
    args: &ModuleArgs,
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    match &args.command {
        ModuleCommand::New(args) => new(args, ctx, output),
        ModuleCommand::Check(args) => check(args, ctx, output),
        ModuleCommand::Kdl(args) => kdl(args, ctx),
    }
}

// --- kdl -------------------------------------------------------------------------

fn translate(module: &Module) -> Result<String, SkogaiError> {
    let export = argc::export(&module.path)?.map_err(|e| {
        let path = module.path.display();
        SkogaiError::Runtime(format!("{path}: argc cannot parse it: {e}"))
    })?;
    Ok(argc::to_kdl(&module.name, &export))
}

fn kdl(args: &KdlArgs, ctx: &SkogaiContext) -> Result<ExitStatus, SkogaiError> {
    let modules = if args.all {
        active_argc_modules(ctx)
    } else {
        find(&args.modules, ctx)?
    };
    for module in &modules {
        let kdl = translate(module)?;
        if args.write {
            let sidecar = extspec::find_sidecar(&module.path)
                .unwrap_or_else(|| extspec::sidecar_path(&module.path));
            atomic_write(&sidecar, kdl.as_bytes())?;
            print(&format!("{}\n", sidecar.display()))?;
        } else {
            print(&kdl)?;
        }
    }
    Ok(ExitStatus::Ok)
}

// --- check -----------------------------------------------------------------------

/// Settings that belong to skogai itself, so any module may name them.
const SHARED_SETTINGS: &[&str] = &[
    "SKOGAI",
    "SKOGAI_AGENT",
    "SKOGAI_COMMANDS",
    "SKOGAI_CONFIG_DIR",
    "SKOGAI_JSON",
    "SKOGAI_LOCAL_DIR",
    "SKOGAI_LOG",
    "SKOGAI_STATE_DIR",
    "SKOGAI_SYSTEM_DIR",
];

/// Bash builtins that argc's generated code or an ordinary script calls. A command is a bash
/// function, so one with such a name replaces the builtin for the whole script.
const BUILTINS: &[&str] = &[
    "alias",
    "bg",
    "bind",
    "break",
    "builtin",
    "caller",
    "cd",
    "command",
    "compgen",
    "complete",
    "compopt",
    "continue",
    "declare",
    "dirs",
    "disown",
    "echo",
    "enable",
    "eval",
    "exec",
    "exit",
    "export",
    "false",
    "fc",
    "fg",
    "getopts",
    "hash",
    "help",
    "history",
    "jobs",
    "kill",
    "let",
    "local",
    "logout",
    "mapfile",
    "popd",
    "printf",
    "pushd",
    "pwd",
    "read",
    "readarray",
    "readonly",
    "return",
    "set",
    "shift",
    "shopt",
    "source",
    "suspend",
    "test",
    "times",
    "trap",
    "true",
    "type",
    "typeset",
    "ulimit",
    "umask",
    "unalias",
    "unset",
    "wait",
];

type Found = Vec<(Level, String)>;

fn check(
    args: &CheckArgs,
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    let modules = if args.modules.is_empty() {
        active_argc_modules(ctx)
    } else {
        find(&args.modules, ctx)?
    };
    let mut findings = Vec::new();
    for module in &modules {
        let found = check_module(module)?.into_iter();
        findings.extend(found.map(|(level, message)| Finding {
            module: module.name.clone(),
            level,
            message,
        }));
    }
    let failed = findings.iter().any(|f| f.level == Level::Error);
    let report = ModuleCheckReport {
        modules: modules.into_iter().map(|m| m.name).collect(),
        findings,
    };

    if output.json {
        output.print_json(&report)?;
    } else {
        for f in &report.findings {
            let level = if f.level == Level::Error {
                "error"
            } else {
                "warn"
            };
            print(&format!("{}  {level:<5}  {}\n", f.module, f.message))?;
        }
        if report.findings.is_empty() {
            output.warn(&format!("no findings: {}", report.modules.join(", ")));
        }
    }
    Ok(if failed && args.strict {
        ExitStatus::Rejected
    } else {
        ExitStatus::Ok
    })
}

fn check_module(module: &Module) -> Result<Found, SkogaiError> {
    let Module { name, path } = module;
    let mut found = Found::new();
    let mut error = |message: String| found.push((Level::Error, message));
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    if !is_valid_command_name(name) || !file.starts_with("skogai-") {
        error("the file must be called skogai-<name>, with <name> in lowercase letters, digits and dashes".to_string());
    }
    if is_builtin_or_reserved(name) {
        error(format!(
            "{name} is a built-in, so this module can never run"
        ));
    }
    if !is_executable_file(path) {
        error(format!("not executable: {}", path.display()));
    }
    let bash = Command::new("bash")
        .arg("-n")
        .arg(path)
        .stdin(Stdio::null())
        .output();
    if bash.is_ok_and(|out| !out.status.success()) {
        error("bash cannot parse it".to_string());
    }
    let export = match argc::export(path)? {
        Ok(export) => export,
        Err(e) => {
            error(format!("argc cannot parse it: {e}"));
            return Ok(found);
        }
    };

    check_tags(name, &export, &mut found);
    for tool in required_tools(&export) {
        if find_on_path(&tool, std::env::var_os("PATH").as_deref()).is_none() {
            found.push((Level::Warn, format!("{tool} is not on PATH")));
        }
    }
    let script = fs::read_to_string(path).unwrap_or_default();
    if script.contains("eval \"$(argc --argc-eval") {
        let message = "a rejected command line exits 1, and skogai's contract says 2; end it the way `skogai module new --argc` does";
        found.push((Level::Warn, message.to_string()));
    }
    match extspec::find_sidecar(path) {
        None => found.push((
            Level::Warn,
            format!(
                "no usage sidecar, so no help or completion; run `skogai module kdl --write {name}`"
            ),
        )),
        Some(sidecar) => {
            let current = fs::read_to_string(&sidecar).unwrap_or_default();
            if current != argc::to_kdl(name, &export) {
                let sidecar = sidecar.display();
                found.push((
                    Level::Error,
                    format!("{sidecar} is out of date; run `skogai module kdl --write {name}`"),
                ));
            }
        }
    }
    Ok(found)
}

/// Every tool named by a `require-tools` tag, on the script or one of its commands.
fn required_tools(cmd: &Value) -> Vec<String> {
    let own = list(cmd, "require_tools").iter().filter_map(Value::as_str);
    let mut tools: Vec<String> = own.map(str::to_string).collect();
    tools.extend(list(cmd, "subcommands").iter().flat_map(required_tools));
    tools.sort();
    tools.dedup();
    tools
}

fn check_tags(name: &str, export: &Value, found: &mut Found) {
    if text(export, "describe").is_empty() {
        let message = "no @describe, so help and completion list it without a description";
        found.push((Level::Error, message.to_string()));
    }
    let prefix = format!("SKOGAI_{}_", name.to_uppercase().replace('-', "_"));
    for id in list(export, "envs").iter().map(|env| text(env, "id")) {
        if id.starts_with("SKOGAI") && !id.starts_with(&prefix) && !SHARED_SETTINGS.contains(&id) {
            let message = format!("setting {id} must start with {prefix}");
            found.push((Level::Error, message));
        }
    }
    let covered = export["metadata"]["effect"].is_string();
    check_command(export, "", covered, found);
}

fn check_command(cmd: &Value, at: &str, covered: bool, found: &mut Found) {
    let label = if at.is_empty() { "the module" } else { at };
    let subs = list(cmd, "subcommands");
    match cmd["metadata"]["effect"].as_str() {
        Some("read" | "write" | "destructive") => {}
        Some(other) => found.push((
            Level::Error,
            format!("{label}: effect {other} is not read, write or destructive"),
        )),
        None if subs.is_empty() && !covered => found.push((
            Level::Warn,
            format!("{label}: no @meta effect, so an agent cannot tell if it is safe"),
        )),
        None => {}
    }
    if !at.is_empty() && text(cmd, "describe").is_empty() {
        found.push((Level::Warn, format!("{label}: no description")));
    }
    // argc reads `=80[`fn`]` as the literal default "80[`fn`]", and says nothing about it.
    for key in ["flag_options", "positionals", "envs"] {
        for param in list(cmd, key).iter().filter(|p| p["inherited"] != true) {
            if let Some(value) = argc::default_value(param).filter(|v| v.contains("[`")) {
                let id = text(param, "id");
                found.push((
                    Level::Error,
                    format!("{label}, {id}: argc took {value} as the default; a default and a choice function cannot be combined"),
                ));
            }
        }
    }
    if let Some(function) = cmd["command_fn"].as_str().filter(|f| BUILTINS.contains(f)) {
        found.push((
            Level::Error,
            format!("{function}() replaces the bash builtin; name it {function}_() and the command is still {function}"),
        ));
    }
    for sub in subs {
        let at = format!("{at} {}", text(sub, "name"));
        check_command(sub, at.trim_start(), covered, found);
    }
}

// --- new -------------------------------------------------------------------------

const RUNNER: &str = "module";
const TEMPLATE: &str = "module.template";

const ARGC_TEMPLATE: &str = r#"#!/usr/bin/env bash
# @describe TODO say what {{name}} is
# @meta version 0.1.0
# @meta binname skogai {{name}}
# @meta require-tools argc

# shellcheck disable=SC2154 # argc_* are assigned by --argc-eval
set -o pipefail

# @cmd TODO say what hello does
# @meta effect read
# @arg who[?`_choice_who`]  TODO say what it is
hello() {
    echo "hello ${argc_who:-world}"
}

# One candidate per line: value, tab, description. Runs on every TAB, so keep it read-only and
# fast. Without the `?` in the tag, argc also rejects anything that is not listed here.
_choice_who() {
    printf 'world\tEveryone\n'
}

# argc exits 1 when it rejects a command line; skogai's contract says 2.
argc_code=$(argc --argc-eval "$0" "$@") || exit
[[ $argc_code != "command cat >&2"*$'\nexit 1' ]] || argc_code=${argc_code%1}2
eval "$argc_code"
"#;

fn new(args: &NewArgs, ctx: &SkogaiContext, output: &Output) -> Result<ExitStatus, SkogaiError> {
    let name = &args.name;
    if !is_valid_command_name(name) {
        return Err(SkogaiError::Usage(format!(
            "invalid module name '{name}': must match ^[a-z][a-z0-9-]*$"
        )));
    }
    if is_builtin_or_reserved(name) {
        return Err(SkogaiError::Usage(format!("{name} is a built-in")));
    }
    let made = if args.argc {
        let commands = || ctx.config_dir.path.join("commands");
        new_argc(name, &args.dir.clone().unwrap_or_else(commands))?
    } else {
        new_folder(name, args.dir.as_deref(), ctx)?
    };
    print(&format!("{}\n", made.display()))?;
    output.warn(&format!("made skogai {name}; try: skogai {name} --help"));
    Ok(ExitStatus::Ok)
}

/// `<dir>/skogai-<name>`, refused when something is there already.
fn free_path(dir: &Path, name: &str) -> Result<PathBuf, SkogaiError> {
    let path = dir.join(format!("skogai-{name}"));
    if path.symlink_metadata().is_ok() {
        let path = path.display();
        return Err(SkogaiError::Usage(format!("already exists: {path}")));
    }
    Ok(path)
}

fn new_argc(name: &str, dir: &Path) -> Result<PathBuf, SkogaiError> {
    let path = free_path(dir, name)?;
    // Before anything is written: without argc the module could not run either.
    let argc = find_on_path("argc", std::env::var_os("PATH").as_deref());
    argc.ok_or_else(|| {
        SkogaiError::Runtime("argc not found on PATH (mise use -g argc)".to_string())
    })?;
    atomic_write(&path, ARGC_TEMPLATE.replace("{{name}}", name).as_bytes())?;
    make_executable(&path).map_err(|e| SkogaiError::io(&path, e))?;
    let module = Module {
        name: name.to_string(),
        path,
    };
    let sidecar = extspec::sidecar_path(&module.path);
    atomic_write(&sidecar, translate(&module)?.as_bytes())?;
    Ok(module.path)
}

fn new_folder(name: &str, dir: Option<&Path>, ctx: &SkogaiContext) -> Result<PathBuf, SkogaiError> {
    let home = ctx
        .commands_dirs
        .iter()
        .map(|d| d.path.as_path())
        .find(|d| is_executable_file(&d.join(RUNNER)) && d.join(TEMPLATE).is_dir())
        .ok_or_else(|| {
            SkogaiError::Runtime(format!(
                "no commands/ directory has the `{RUNNER}` runner and {TEMPLATE}/; use --argc for a module that needs neither"
            ))
        })?;
    let dir = dir.unwrap_or(home);
    let link = free_path(dir, name)?;
    let folder = dir.join(name);
    if !folder.exists() {
        copy_dir(&home.join(TEMPLATE), &folder)?;
    } else if !folder.is_dir() {
        let folder = folder.display();
        return Err(SkogaiError::Usage(format!("not a folder: {folder}")));
    }
    fill_in(&folder, name)?;
    let same = fs::canonicalize(dir).ok() == fs::canonicalize(home).ok();
    let target = if same {
        PathBuf::from(RUNNER)
    } else {
        fs::canonicalize(home.join(RUNNER)).map_err(|e| SkogaiError::io(home, e))?
    };
    symlink(&target, &link).map_err(|e| SkogaiError::io(&link, e))?;
    Ok(folder)
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, SkogaiError> {
    let read = || {
        fs::read_dir(dir)?
            .map(|entry| Ok(entry?.path()))
            .collect::<std::io::Result<_>>()
    };
    read().map_err(|e| SkogaiError::io(dir, e))
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), SkogaiError> {
    fs::create_dir_all(to).map_err(|e| SkogaiError::io(to, e))?;
    for path in entries(from)? {
        let target = to.join(path.file_name().unwrap_or_default());
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            fs::copy(&path, &target).map_err(|e| SkogaiError::io(&path, e))?;
        }
    }
    Ok(())
}

/// Put the name where the template says `{{name}}`, in every text file of the folder.
fn fill_in(dir: &Path, name: &str) -> Result<(), SkogaiError> {
    for path in entries(dir)? {
        // A dropped-in folder may link elsewhere; only its own files are changed.
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            fill_in(&path, name)?;
        } else if let Ok(text) = fs::read_to_string(&path)
            && text.contains("{{name}}")
        {
            atomic_write(&path, text.replace("{{name}}", name).as_bytes())?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn symlink(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(not(unix))]
fn symlink(_target: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}
