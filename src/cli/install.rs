use std::process::Command;

use clap::Args;

use crate::error::{ExitStatus, SkogaiError};
use crate::ext::process_exit_code;

/// The packslip tool id that mise installs skogai from.
pub const TOOL: &str = "packslip:github.com/skogai/cli";

#[derive(Debug, Args)]
pub struct InstallArgs {
    /// The version to install and pin in mise's global config
    #[arg(value_name = "VERSION", default_value = "latest")]
    release: String,
}

/// Runs `mise use -g` for skogai, past the two things that hold back a fresh release: mise's
/// cached version list (`MISE_FETCH_REMOTE_VERSIONS_CACHE=0`) and its default 24h
/// `minimum_release_age` (`--minimum-release-age 0s`).
pub fn run(args: &InstallArgs) -> Result<ExitStatus, SkogaiError> {
    let status = Command::new("mise")
        .env("MISE_FETCH_REMOTE_VERSIONS_CACHE", "0")
        .args(mise_args(&args.release))
        .status()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                SkogaiError::Runtime(
                    "mise was not found on PATH; without mise, run scripts/install.sh again".into(),
                )
            } else {
                SkogaiError::io("mise", error)
            }
        })?;
    Ok(ExitStatus::External(process_exit_code(&status)))
}

fn mise_args(version: &str) -> Vec<String> {
    vec![
        "use".into(),
        "--global".into(),
        "--minimum-release-age".into(),
        "0s".into(),
        format!("{TOOL}@{version}"),
    ]
}
