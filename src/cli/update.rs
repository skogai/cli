//! `skogai update`: bring skogai, the hub and every module's install up to date, in that order.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args;

use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::ext::{discover_externals, exec_external, process_exit_code};
use crate::extspec::resolve_active;

/// The packslip tool id that mise installs skogai from.
pub const TOOL: &str = "packslip:github.com/skogai/cli";

#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// The skogai version to install and pin in mise's global config
    #[arg(value_name = "VERSION", default_value = "latest")]
    release: String,

    /// Print the steps without running them
    #[arg(long)]
    dry_run: bool,
}

/// One step of an update. Each runs in the foreground with inherited stdio.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// `mise use -g` for skogai, past mise's cached version list and its 24h release-age hold.
    SelfUpdate(String),
    /// `git submodule update --init` for the hub's submodules that are not checked out yet.
    /// Checked-out ones are left alone, so a submodule on a branch ahead of the hub stays there.
    InitSubmodules(PathBuf, Vec<String>),
    /// `mise install` in the hub: the tools in its mise config.
    HubTools(PathBuf),
    /// `skogai <name> install` for an external command whose spec has an `install` verb.
    ExternalInstall(String),
}

impl Step {
    fn label(&self) -> String {
        match self {
            Self::SelfUpdate(release) => format!(
                "MISE_FETCH_REMOTE_VERSIONS_CACHE=0 mise use --global --minimum-release-age 0s {TOOL}@{release}"
            ),
            Self::InitSubmodules(hub, paths) => format!(
                "git -C {} submodule update --init -- {}",
                hub.display(),
                paths.join(" ")
            ),
            Self::HubTools(hub) => format!("mise -C {} install", hub.display()),
            Self::ExternalInstall(name) => format!("skogai {name} install"),
        }
    }

    fn run(&self, ctx: &SkogaiContext) -> Result<u8, SkogaiError> {
        match self {
            Self::SelfUpdate(release) => {
                let mut cmd = Command::new("mise");
                cmd.env("MISE_FETCH_REMOTE_VERSIONS_CACHE", "0").args([
                    "use",
                    "--global",
                    "--minimum-release-age",
                    "0s",
                    &format!("{TOOL}@{release}"),
                ]);
                status(cmd, "mise")
            }
            Self::InitSubmodules(hub, paths) => {
                let mut cmd = Command::new("git");
                cmd.current_dir(hub)
                    .args(["submodule", "update", "--init", "--"])
                    .args(paths);
                status(cmd, "git")
            }
            Self::HubTools(hub) => {
                let mut cmd = Command::new("mise");
                cmd.current_dir(hub).arg("install");
                status(cmd, "mise")
            }
            Self::ExternalInstall(name) => {
                let args = [OsString::from(name), OsString::from("install")];
                Ok(exec_external(&args, ctx)?.code())
            }
        }
    }
}

fn status(mut cmd: Command, program: &str) -> Result<u8, SkogaiError> {
    let status = cmd.status().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            SkogaiError::Runtime(format!("{program} was not found on PATH"))
        } else {
            SkogaiError::io(program, error)
        }
    })?;
    Ok(process_exit_code(&status))
}

/// Hub submodules that `git submodule status` marks `-` (not initialized).
fn uninitialized_submodules(hub: &Path) -> Vec<String> {
    let Ok(out) = Command::new("git")
        .current_dir(hub)
        .args(["submodule", "status"])
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix('-'))
        .filter_map(|rest| rest.split_whitespace().nth(1))
        .map(str::to_string)
        .collect()
}

/// External commands whose usage spec declares an `install` subcommand, in discovery order.
fn installable_externals(ctx: &SkogaiContext) -> Vec<String> {
    let path_env = std::env::var_os("PATH");
    let externals = discover_externals(ctx, path_env.as_deref());
    resolve_active(&externals)
        .into_iter()
        .filter(|spec| {
            spec.command()
                .is_some_and(|cmd| cmd.subcommands.contains_key("install"))
        })
        .map(|spec| spec.name)
        .collect()
}

fn plan(args: &UpdateArgs, ctx: &SkogaiContext) -> Vec<Step> {
    let mut steps = vec![Step::SelfUpdate(args.release.clone())];
    if let Some(hub) = ctx.hub_dir.as_ref().filter(|hub| hub.exists) {
        let missing = uninitialized_submodules(&hub.path);
        if !missing.is_empty() {
            steps.push(Step::InitSubmodules(hub.path.clone(), missing));
        }
        steps.push(Step::HubTools(hub.path.clone()));
    }
    steps.extend(
        installable_externals(ctx)
            .into_iter()
            .map(Step::ExternalInstall),
    );
    steps
}

/// Runs every step in order and stops at the first that fails, passing its exit code through.
pub fn run(args: &UpdateArgs, ctx: &SkogaiContext) -> Result<ExitStatus, SkogaiError> {
    for step in plan(args, ctx) {
        eprintln!("# {}", step.label());
        if args.dry_run {
            continue;
        }
        let code = step.run(ctx)?;
        if code != 0 {
            return Ok(ExitStatus::External(code));
        }
    }
    Ok(ExitStatus::Ok)
}
