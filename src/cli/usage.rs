use std::io::Write;

use clap::Args;

use crate::cli::spec::{build_inlined_spec, build_usage_spec};
use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::{ext, extspec};

#[derive(Debug, Args)]
pub struct UsageArgs {
    /// Include every active external command instead of the `mount` that finds them
    #[arg(long)]
    pub all: bool,
}

pub fn run(args: &UsageArgs, ctx: &SkogaiContext) -> Result<ExitStatus, SkogaiError> {
    let spec = if args.all {
        let path_env = std::env::var_os("PATH");
        let found = ext::discover_externals(ctx, path_env.as_deref());
        let kdl = extspec::resolve_active(&found).into_iter().map(|s| s.kdl);
        build_inlined_spec(kdl.collect())?
    } else {
        build_usage_spec()
    };
    let mut stdout = std::io::stdout().lock();
    write!(stdout, "{spec}").map_err(|e| SkogaiError::Io {
        path: None,
        source: e,
    })?;
    Ok(ExitStatus::Ok)
}
