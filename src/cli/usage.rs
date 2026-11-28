use std::io::Write;

use clap::Args;

use crate::cli::build_usage_spec;
use crate::error::{ExitStatus, SkogaiError};
use crate::output::Output;

#[derive(Debug, Args)]
pub struct UsageArgs {}

pub fn run(_args: &UsageArgs, _output: &Output) -> Result<ExitStatus, SkogaiError> {
    let spec = build_usage_spec();
    let mut stdout = std::io::stdout().lock();
    write!(stdout, "{spec}").map_err(|e| SkogaiError::Io {
        path: None,
        source: e,
    })?;
    Ok(ExitStatus::Ok)
}
