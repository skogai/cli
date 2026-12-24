pub mod argc;
pub mod cli;
pub mod context;
pub mod error;
pub mod ext;
pub mod extspec;
pub mod fs;
pub mod output;

use std::ffi::OsString;
use std::io::Write;

use clap::Parser;
use clap::error::ErrorKind;

use crate::cli::Cli;
use crate::error::ExitStatus;

pub use crate::cli::build_usage_spec;

/// Run `skogai` using `std::env::args_os()`.
#[must_use]
pub fn run() -> ExitStatus {
    run_from(std::env::args_os())
}

/// Run `skogai` with an explicit argument iterator.
#[must_use]
pub fn run_from<I, T>(args: I) -> ExitStatus
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let parsed = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(err) => {
            let kind = err.kind();
            let _ = err.print();
            return match kind {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => ExitStatus::Ok,
                _ => ExitStatus::Usage,
            };
        }
    };

    match cli::dispatch(parsed) {
        Ok(status) => status,
        Err(err) => {
            if err.should_print() {
                let _ = writeln!(std::io::stderr().lock(), "error: {err}");
            }
            err.exit_status()
        }
    }
}
