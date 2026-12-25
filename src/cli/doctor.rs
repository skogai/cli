use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use clap::Args;
use schemars::JsonSchema;
use serde::Serialize;

use crate::context::{SkogaiContext, ValueSource};
use crate::error::{ExitStatus, SkogaiError};
use crate::ext::{self, DiscoveredExternal};
use crate::extspec;
use crate::output::Output;

mod claude;
mod fix;
mod fnox;
mod identity;
mod mise;
mod shell;
mod submodules;

pub use fix::{FixItem, FixStatus};
pub use mise::MiseEnv;

#[derive(Debug, Args)]
pub struct DoctorArgs {
    /// Exit with code 3 if any required check fails
    #[arg(long)]
    pub strict: bool,

    /// Repair what can be repaired safely, then check again
    #[arg(long)]
    pub fix: bool,

    /// Show what --fix would do without doing it
    #[arg(long, requires = "fix")]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

impl CheckStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckItem {
    pub name: String,
    pub category: &'static str,
    pub required: bool,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DoctorReport {
    pub verdict: CheckStatus,
    pub strict: bool,
    pub checks: Vec<CheckItem>,
    pub external_commands: Vec<DiscoveredExternal>,
    /// With --fix: one entry per check that was not ok. The checks above ran after the fixes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixes: Option<Vec<FixItem>>,
}

#[must_use]
pub fn build_report(
    ctx: &SkogaiContext,
    path_env: Option<&OsStr>,
    mise_env: &MiseEnv,
    strict: bool,
) -> DoctorReport {
    let mut checks = vec![
        // 1. SkogAI paths.
        check_hub_dir(ctx),
        check_dir_path(
            "local_dir",
            &ctx.local_dir.path,
            ctx.local_dir.source,
            false,
        ),
        check_dir_path(
            "config_dir",
            &ctx.config_dir.path,
            ctx.config_dir.source,
            false,
        ),
        check_dir_path(
            "state_dir",
            &ctx.state_dir.path,
            ctx.state_dir.source,
            false,
        ),
        check_dir_path(
            "system_dir",
            &ctx.system_dir.path,
            ctx.system_dir.source,
            false,
        ),
        check_log_file(&ctx.log_file.path),
        // 2. Toolchain binaries.
        check_tool("git", true, path_env),
        check_tool("mise", false, path_env),
        check_tool("usage", false, path_env),
        check_tool("fnox", false, path_env),
    ];

    // 3. mise reads the hub config, meets min_version, and has the hub tools installed.
    let hub = ctx
        .hub_dir
        .as_ref()
        .map(|h| h.path.as_path())
        .filter(|h| h.is_dir());
    let mise_bin = find_on_path("mise", path_env);
    let mise_checks = mise::checks(hub, mise_bin.as_deref(), mise_env);
    // mise commands that read hub sections only make sense once mise loads the hub config.
    let hub_loaded = mise_checks
        .iter()
        .any(|c| c.name == "mise_config_loaded" && c.status == CheckStatus::Ok);
    let hub_mise = mise_bin.as_deref().filter(|_| hub_loaded);
    checks.extend(mise_checks);

    // 4. Submodules are checked out.
    checks.extend(submodules::checks(
        hub,
        find_on_path("git", path_env).as_deref(),
    ));

    // 5. fnox age key is in place and the hub's secrets decrypt.
    checks.extend(fnox::checks(hub, mise_env.home.as_deref(), hub_mise));

    // 6. The shell has mise active and skogai completions.
    if let Some(hub) = hub.filter(|h| h.join(mise::HUB_CONFIG_REL).is_file()) {
        checks.extend(shell::checks(hub, hub_mise, mise_env));
    }

    // 7. Claude Code knows where skogai's plugins come from, and has them up to date.
    checks.extend(claude::checks(
        find_on_path("claude", path_env).as_deref(),
        mise_env.claude_config_dir.as_deref(),
    ));

    // 8. The active agent and repo.
    checks.extend(identity::checks(ctx));

    // 9. Discovered external `skogai-*` commands.
    let external_commands = ext::discover_externals(ctx, path_env);
    let active_count = external_commands.iter().filter(|c| !c.shadowed).count();
    let shadowed_count = external_commands.iter().filter(|c| c.shadowed).count();
    let ext_status = if shadowed_count > 0 {
        CheckStatus::Warn
    } else {
        CheckStatus::Ok
    };
    checks.push(CheckItem {
        name: "external_commands".to_string(),
        category: "commands",
        required: false,
        status: ext_status,
        detail: format!("{active_count} active, {shadowed_count} shadowed"),
    });

    checks.push(check_command_specs(&external_commands));

    let verdict = if checks.iter().any(|c| c.status == CheckStatus::Fail) {
        CheckStatus::Fail
    } else if checks.iter().any(|c| c.status == CheckStatus::Warn) {
        CheckStatus::Warn
    } else {
        CheckStatus::Ok
    };

    DoctorReport {
        verdict,
        strict,
        checks,
        external_commands,
        fixes: None,
    }
}

/// A spec that does not parse costs an extension its completion, help and effect, and
/// nothing else says so.
fn check_command_specs(externals: &[DiscoveredExternal]) -> CheckItem {
    let broken: Vec<String> = externals
        .iter()
        .filter(|ext| !ext.shadowed)
        .filter_map(extspec::broken_spec)
        .map(|reason| reason.lines().collect::<Vec<_>>().join(" "))
        .collect();
    let (status, detail) = if broken.is_empty() {
        (CheckStatus::Ok, "no broken usage specs".to_string())
    } else {
        let detail = format!("ignored, fix and `usage lint`: {}", broken.join("; "));
        (CheckStatus::Warn, detail)
    };
    CheckItem {
        name: "command_specs".to_string(),
        category: "commands",
        required: false,
        status,
        detail,
    }
}

fn check_hub_dir(ctx: &SkogaiContext) -> CheckItem {
    match &ctx.hub_dir {
        Some(hub) if hub.path.is_dir() => CheckItem {
            name: "hub_dir".to_string(),
            category: "path",
            required: hub.source == ValueSource::Env,
            status: CheckStatus::Ok,
            detail: format!("{} ({})", hub.path.display(), hub.source.as_str()),
        },
        Some(hub) => CheckItem {
            name: "hub_dir".to_string(),
            category: "path",
            required: true,
            status: CheckStatus::Fail,
            detail: format!(
                "{} does not exist or is not a directory ({})",
                hub.path.display(),
                hub.source.as_str()
            ),
        },
        None => CheckItem {
            name: "hub_dir".to_string(),
            category: "path",
            required: false,
            status: CheckStatus::Warn,
            detail: "not found (set SKOGAI or run inside a .skogai/ hub)".to_string(),
        },
    }
}

fn check_dir_path(name: &str, path: &Path, source: ValueSource, warn_missing: bool) -> CheckItem {
    match fs::metadata(path) {
        Ok(meta) if meta.is_dir() => CheckItem {
            name: name.to_string(),
            category: "path",
            required: false,
            status: CheckStatus::Ok,
            detail: format!("{} ({})", path.display(), source.as_str()),
        },
        Ok(_) => CheckItem {
            name: name.to_string(),
            category: "path",
            required: true,
            status: CheckStatus::Fail,
            detail: format!("{} exists but is not a directory", path.display()),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => CheckItem {
            name: name.to_string(),
            category: "path",
            required: false,
            status: if warn_missing {
                CheckStatus::Warn
            } else {
                CheckStatus::Ok
            },
            detail: format!("{} (not created yet, {})", path.display(), source.as_str()),
        },
        Err(err) => CheckItem {
            name: name.to_string(),
            category: "path",
            required: true,
            status: CheckStatus::Fail,
            detail: format!("{} ({}): {err}", path.display(), source.as_str()),
        },
    }
}

fn check_log_file(path: &Path) -> CheckItem {
    match fs::metadata(path) {
        Ok(meta) if meta.is_file() => match fs::File::open(path) {
            Ok(_) => CheckItem {
                name: "log_file".to_string(),
                category: "path",
                required: false,
                status: CheckStatus::Ok,
                detail: format!("{} (readable)", path.display()),
            },
            Err(err) => CheckItem {
                name: "log_file".to_string(),
                category: "path",
                required: true,
                status: CheckStatus::Fail,
                detail: format!("{} is not readable: {err}", path.display()),
            },
        },
        Ok(_) => CheckItem {
            name: "log_file".to_string(),
            category: "path",
            required: true,
            status: CheckStatus::Fail,
            detail: format!("{} exists but is not a regular file", path.display()),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => CheckItem {
            name: "log_file".to_string(),
            category: "path",
            required: false,
            status: CheckStatus::Ok,
            detail: format!("{} (not created yet)", path.display()),
        },
        Err(err) => CheckItem {
            name: "log_file".to_string(),
            category: "path",
            required: true,
            status: CheckStatus::Fail,
            detail: format!("{}: {err}", path.display()),
        },
    }
}

fn check_tool(name: &str, required: bool, path_env: Option<&OsStr>) -> CheckItem {
    if let Some(found) = find_on_path(name, path_env) {
        CheckItem {
            name: name.to_string(),
            category: "tool",
            required,
            status: CheckStatus::Ok,
            detail: found.display().to_string(),
        }
    } else {
        CheckItem {
            name: name.to_string(),
            category: "tool",
            required,
            status: if required {
                CheckStatus::Fail
            } else {
                CheckStatus::Warn
            },
            detail: "not found on PATH".to_string(),
        }
    }
}

pub(crate) fn find_on_path(bin: &str, path_env: Option<&OsStr>) -> Option<PathBuf> {
    let raw = path_env?;
    for dir in std::env::split_paths(raw) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(bin);
        if is_executable(&candidate) {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            for ext in ["exe", "cmd", "bat"] {
                let with_ext = dir.join(format!("{bin}.{ext}"));
                if is_executable(&with_ext) {
                    return Some(with_ext);
                }
            }
        }
    }
    None
}

/// Run a tool in `cwd` and return its stdout, or the first stderr line on failure.
fn run_capture(bin: &Path, args: &[&str], cwd: &Path) -> Result<String, String> {
    let output = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let first = stderr.lines().map(str::trim).find(|l| !l.is_empty());
        Err(first.map_or_else(|| output.status.to_string(), str::to_string))
    }
}

/// Run a tool in `cwd` with its output discarded, for commands whose output may hold
/// secrets. On failure only the exit status comes back.
fn run_silent(bin: &Path, args: &[&str], cwd: &Path) -> Result<(), String> {
    let status = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(status.to_string())
    }
}

fn is_executable(path: &Path) -> bool {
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

fn print_fixes(out: &mut impl Write, fixes: &[FixItem]) -> std::io::Result<()> {
    if fixes.is_empty() {
        return writeln!(out, "fixes: nothing to fix");
    }
    writeln!(out, "fixes:")?;
    let width = fixes.iter().map(|f| f.check.len()).max().unwrap_or(0);
    for fix in fixes {
        writeln!(
            out,
            "  {:<7}  {:<width$}  {}",
            fix.status.as_str(),
            fix.check,
            fix.detail,
        )?;
    }
    Ok(())
}

pub fn run(
    args: &DoctorArgs,
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    let path_env = std::env::var_os("PATH");
    let env = MiseEnv::from_process();
    let mut report = build_report(ctx, path_env.as_deref(), &env, args.strict);
    if args.fix {
        let git = find_on_path("git", path_env.as_deref());
        let mise = find_on_path("mise", path_env.as_deref());
        let tools = fix::Tools {
            git: git.as_deref(),
            mise: mise.as_deref(),
        };
        let hub = ctx.hub_dir.as_ref().map(|h| h.path.as_path());
        let fixes = fix::fix_all(&report.checks, hub, &env, &tools, args.dry_run);
        if fixes.iter().any(|f| f.status == FixStatus::Fixed) {
            report = build_report(ctx, path_env.as_deref(), &env, args.strict);
        }
        report.fixes = Some(fixes);
    }

    if output.json {
        output.print_json(&report)?;
    } else {
        let mut stdout = std::io::stdout().lock();
        let name_width = report
            .checks
            .iter()
            .map(|c| c.name.len())
            .max()
            .unwrap_or(0);

        writeln!(stdout, "verdict: {}", report.verdict.as_str()).map_err(|e| SkogaiError::Io {
            path: None,
            source: e,
        })?;
        for check in &report.checks {
            writeln!(
                stdout,
                "  {:<4}  {:<width$}  {}",
                check.status.as_str(),
                check.name,
                check.detail,
                width = name_width,
            )
            .map_err(|e| SkogaiError::Io {
                path: None,
                source: e,
            })?;
        }
        if let Some(fixes) = &report.fixes {
            print_fixes(&mut stdout, fixes).map_err(|e| SkogaiError::Io {
                path: None,
                source: e,
            })?;
        }
    }

    let fix_failed = report
        .fixes
        .iter()
        .flatten()
        .any(|f| f.status == FixStatus::Failed);
    if fix_failed {
        Ok(ExitStatus::Io)
    } else if args.strict && report.verdict == CheckStatus::Fail {
        Ok(ExitStatus::Rejected)
    } else {
        Ok(ExitStatus::Ok)
    }
}
