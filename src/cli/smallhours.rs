use std::ffi::OsString;
use std::process::Command;

use clap::Args;

use crate::error::{ExitStatus, SkogaiError};
use crate::ext::process_exit_code;

#[derive(Debug, Args)]
pub struct SmallhoursArgs {
    /// Arguments forwarded to smallhours, which must be installed on PATH
    #[arg(
        value_name = "ARGS",
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    args: Vec<OsString>,
}

pub fn run(args: &SmallhoursArgs) -> Result<ExitStatus, SkogaiError> {
    let status = Command::new("smallhours")
        .args(&args.args)
        .status()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                SkogaiError::Runtime("smallhours was not found on PATH".into())
            } else {
                SkogaiError::io("smallhours", error)
            }
        })?;
    Ok(ExitStatus::External(process_exit_code(&status)))
}
