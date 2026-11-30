use std::io::Write;

use clap::Args;
use serde::Serialize;

use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::ext::{self, BUILTIN_COMMANDS};
use crate::extspec;
use crate::output::Output;

#[derive(Debug, Args)]
pub struct CommandsArgs {
    /// Print the usage spec (KDL) of every active external command, for `mount`
    #[arg(long)]
    pub usage: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CommandKind {
    Builtin,
    External,
}

impl CommandKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::External => "external",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CommandEntry {
    pub name: String,
    pub kind: CommandKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub shadowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadowed_by: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CommandsReport {
    pub commands: Vec<CommandEntry>,
}

#[must_use]
pub fn build_report(ctx: &SkogaiContext, path_env: Option<&std::ffi::OsStr>) -> CommandsReport {
    let mut commands: Vec<CommandEntry> = BUILTIN_COMMANDS
        .iter()
        .map(|(name, desc)| CommandEntry {
            name: (*name).to_string(),
            kind: CommandKind::Builtin,
            description: Some((*desc).to_string()),
            path: None,
            shadowed: false,
            shadowed_by: None,
        })
        .collect();

    for found in ext::discover_externals(ctx, path_env) {
        commands.push(CommandEntry {
            name: found.name,
            kind: CommandKind::External,
            description: None,
            path: Some(found.path.display().to_string()),
            shadowed: found.shadowed,
            shadowed_by: found.shadowed_by,
        });
    }

    CommandsReport { commands }
}

/// Write the usage spec of every active (unshadowed) external command, in discovery order.
fn print_external_usage(
    ctx: &SkogaiContext,
    path_env: Option<&std::ffi::OsStr>,
) -> Result<(), SkogaiError> {
    let mut stdout = std::io::stdout().lock();
    for found in ext::discover_externals(ctx, path_env)
        .iter()
        .filter(|f| !f.shadowed)
    {
        let spec = extspec::resolve(found);
        stdout
            .write_all(spec.kdl.as_bytes())
            .map_err(|e| SkogaiError::Io {
                path: None,
                source: e,
            })?;
    }
    Ok(())
}

pub fn run(
    args: &CommandsArgs,
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    let path_env = std::env::var_os("PATH");
    if args.usage {
        print_external_usage(ctx, path_env.as_deref())?;
        return Ok(ExitStatus::Ok);
    }
    let report = build_report(ctx, path_env.as_deref());

    if output.json {
        output.print_json(&report)?;
        return Ok(ExitStatus::Ok);
    }

    let mut stdout = std::io::stdout().lock();
    let name_width = report
        .commands
        .iter()
        .map(|c| c.name.len())
        .max()
        .unwrap_or(0);

    for cmd in &report.commands {
        let info = match (&cmd.description, &cmd.path, cmd.shadowed, &cmd.shadowed_by) {
            (Some(desc), _, _, _) => desc.clone(),
            (_, Some(path), true, Some(by)) => format!("{path} (shadowed by {by})"),
            (_, Some(path), true, None) => format!("{path} (shadowed)"),
            (_, Some(path), false, _) => path.clone(),
            _ => String::new(),
        };
        writeln!(
            stdout,
            "{:<width$}  {:<8}  {}",
            cmd.name,
            cmd.kind.as_str(),
            info,
            width = name_width,
        )
        .map_err(|e| SkogaiError::Io {
            path: None,
            source: e,
        })?;
    }

    Ok(ExitStatus::Ok)
}
