//! `skogai events`: what the skogai-events Claude Code plugin runs.
//!
//! `hook` writes the detailed event log of one worktree and does what each event is
//! configured to do. `publish` sends a summary of a session to the hub's run log, and
//! `expand` follows that summary back to the detailed rows.

mod git;
mod hook;
mod journal;
mod publish;
mod rows;
mod settings;

use clap::{Args, Subcommand};

use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::output::Output;

pub use hook::{HOOK_EVENTS, hooks_json};

#[derive(Debug, Args)]
pub struct EventsArgs {
    #[command(subcommand)]
    pub command: EventsCommand,
}

#[derive(Debug, Subcommand)]
pub enum EventsCommand {
    /// Log one Claude Code hook event, read as JSON on stdin, and act on it
    ///
    /// Appends the event to .skogai/logs/event.jsonl at the git root, then does what the
    /// plugin's settings switch on for it: journal, state files, git steps, publishing. The
    /// settings come from the CLAUDE_PLUGIN_OPTION_* variables Claude Code exports to hooks.
    ///
    /// Claude Code blocks the event when a hook exits 2, so hooks.json ends every call with
    /// `|| exit 1`.
    Hook(HookArgs),

    /// Summarize a session into the run log, with a reference to its detailed rows
    Publish(PublishArgs),

    /// Print the detailed rows a published run refers to
    Expand(ExpandArgs),
}

#[derive(Debug, Args)]
pub struct HookArgs {
    /// Hook event name, such as Stop; used when the JSON has no hook_event_name
    #[arg(value_name = "EVENT")]
    pub event: String,
}

#[derive(Debug, Default, Args)]
pub struct PublishArgs {
    /// Session to publish (default: the latest one in the event log)
    #[arg(long, value_name = "ID")]
    pub session: Option<String>,

    /// Summary (default: the first line of the session's first prompt)
    #[arg(long, value_name = "TEXT")]
    pub goal: Option<String>,

    /// Outcome (default: failed if a StopFailure was logged, else done)
    #[arg(long, value_name = "OUTCOME")]
    pub outcome: Option<String>,

    /// Publish again when the run log already has this session, or when it has no prompt
    #[arg(long)]
    pub force: bool,

    /// Print the rows instead of writing them
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct ExpandArgs {
    /// Run ID (the session ID) or a unique prefix
    #[arg(value_name = "RUN")]
    pub run: String,
}

pub fn run(
    args: &EventsArgs,
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    match &args.command {
        EventsCommand::Hook(args) => hook::run(args, ctx)?,
        EventsCommand::Publish(args) => {
            let log = ctx.local_dir.path.join("logs/event.jsonl");
            publish::publish(args, &log, &ctx.cwd, &ctx.log_file.path, output)?;
        }
        EventsCommand::Expand(args) => publish::expand(args, &ctx.log_file.path)?,
    }
    Ok(ExitStatus::Ok)
}
