use std::io::Write;

use clap::Args;
use usage::docs::manpage::ManpageRenderer;

use crate::cli::spec::build_docs_spec;
use crate::error::{ExitStatus, SkogaiError};

#[derive(Debug, Args)]
pub struct ManpageArgs {}

pub fn run(_args: &ManpageArgs) -> Result<ExitStatus, SkogaiError> {
    let spec = build_docs_spec();
    let page = ManpageRenderer::new(spec).render()?;
    let mut stdout = std::io::stdout().lock();
    write!(stdout, "{page}").map_err(|e| SkogaiError::Io {
        path: None,
        source: e,
    })?;
    Ok(ExitStatus::Ok)
}
