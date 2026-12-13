//! `skogai help [COMMAND]...`: clap's help for built-ins, the usage spec for externals.

use std::io::Write;

use clap::{Args, CommandFactory};
use usage::docs::cli::{Style, render_help_styled};

use crate::cli::Cli;
use crate::cli::spec::build_inlined_spec;
use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::ext;
use crate::extspec;
use crate::output::Output;

#[derive(Debug, Args)]
pub struct HelpArgs {
    /// Command path, such as `log runs` (default: skogai itself)
    #[arg(value_name = "COMMAND")]
    pub command: Vec<String>,
}

pub fn run(
    args: &HelpArgs,
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    let color = output.use_color_stdout();
    let page = match args.command.first() {
        Some(name) if !ext::is_builtin_or_reserved(name) => external_help(args, name, ctx, color)?,
        _ => builtin_help(&args.command, color)?,
    };
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", page.trim_end()).map_err(|e| SkogaiError::Io {
        path: None,
        source: e,
    })?;
    Ok(ExitStatus::Ok)
}

fn unknown(path: &[String]) -> SkogaiError {
    SkogaiError::Usage(format!(
        "no such command: {}. Run `skogai commands` to list available commands.",
        path.join(" ")
    ))
}

fn builtin_help(path: &[String], color: bool) -> Result<String, SkogaiError> {
    let mut root = Cli::command();
    root.build();
    let mut cmd = &mut root;
    for name in path {
        cmd = cmd.find_subcommand_mut(name).ok_or_else(|| unknown(path))?;
    }
    let page = cmd.render_long_help();
    Ok(if color {
        page.ansi().to_string()
    } else {
        page.to_string()
    })
}

fn external_help(
    args: &HelpArgs,
    name: &str,
    ctx: &SkogaiContext,
    color: bool,
) -> Result<String, SkogaiError> {
    let path_env = std::env::var_os("PATH");
    let found = ext::discover_externals(ctx, path_env.as_deref())
        .into_iter()
        .find(|e| e.name == name && !e.shadowed)
        .ok_or_else(|| unknown(&args.command))?;

    let mut spec = build_inlined_spec(extspec::resolve(&found).kdl)?;
    // skogai's global flags are not passed on, so they are not the extension's to show.
    spec.cmd.flags.clear();
    let mut cmd = &spec.cmd;
    for part in &args.command {
        cmd = cmd
            .find_subcommand(part)
            .ok_or_else(|| unknown(&args.command))?;
    }
    let style = if color { Style::COLOURED } else { Style::PLAIN };
    Ok(render_help_styled(&spec, cmd, true, style))
}
