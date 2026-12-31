use std::io::Write;

use clap::Args;
use schemars::JsonSchema;
use serde::Serialize;

use crate::cli::build_usage_spec;
use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::ext::{self, ModuleLayer};
use crate::extspec::{self, SpecSource, worst_effect};
use crate::output::Output;

#[derive(Debug, Args)]
pub struct CommandsArgs {
    /// Print the usage spec (KDL) of every active external command, for `mount`
    #[arg(long)]
    pub usage: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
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

#[derive(Debug, Serialize, JsonSchema)]
pub struct CommandEntry {
    pub name: String,
    pub kind: CommandKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The worst the command can do: `read`, `write` or `destructive`. Absent means unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<&'static str>,
    /// Where an external command's description and effect come from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spec: Option<SpecSource>,
    /// Named discovery layer for an external command (`env`, `local`, `config`, `system`, `path`, `shipped`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<ModuleLayer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub shadowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadowed_by: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CommandsReport {
    pub commands: Vec<CommandEntry>,
}

#[must_use]
pub fn build_report(ctx: &SkogaiContext, path_env: Option<&std::ffi::OsStr>) -> CommandsReport {
    let mut commands: Vec<CommandEntry> = build_usage_spec()
        .cmd
        .subcommands
        .into_values()
        .filter(|cmd| !cmd.hide)
        .map(|cmd| CommandEntry {
            effect: worst_effect(&cmd).map(|e| e.as_str()),
            name: cmd.name,
            kind: CommandKind::Builtin,
            description: cmd.help,
            spec: None,
            layer: None,
            path: None,
            shadowed: false,
            shadowed_by: None,
        })
        .collect();

    let externals = ext::discover_externals(ctx, path_env);
    let mut specs = extspec::resolve_active(&externals).into_iter();
    for found in externals {
        // Specs come back for the active commands only, in the same order.
        let spec = if found.shadowed { None } else { specs.next() };
        let cmd = spec.as_ref().and_then(extspec::ExternalSpec::command);
        commands.push(CommandEntry {
            name: found.name,
            kind: CommandKind::External,
            effect: cmd
                .as_ref()
                .and_then(worst_effect)
                .map(|effect| effect.as_str()),
            description: cmd.and_then(|cmd| cmd.help),
            spec: spec.map(|spec| spec.source),
            layer: Some(found.layer),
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
    for spec in extspec::resolve_active(&ext::discover_externals(ctx, path_env)) {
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
            (Some(desc), Some(path), false, _) => format!("{desc}  [{path}]"),
            (Some(desc), _, _, _) => desc.clone(),
            (_, Some(path), true, Some(by)) => format!("{path} (shadowed by {by})"),
            (_, Some(path), true, None) => format!("{path} (shadowed)"),
            (_, Some(path), false, _) => path.clone(),
            _ => String::new(),
        };
        writeln!(
            stdout,
            "{:<width$}  {:<8}  {:<11}  {}",
            cmd.name,
            cmd.kind.as_str(),
            cmd.effect.unwrap_or("-"),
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
