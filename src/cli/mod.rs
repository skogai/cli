pub mod commands;
pub mod complete;
pub mod doctor;
pub mod env;
pub mod events;
pub mod help;
pub mod log;
pub mod manpage;
pub mod module;
pub mod plugin;
pub mod smallhours;
pub mod spec;
pub mod update;
pub mod usage;

use std::ffi::OsString;

use clap::{Parser, Subcommand};

use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::ext;
use crate::output::{GlobalOpts, Output};

pub use spec::build_usage_spec;

/// The SkogAI command-line entrypoint.
#[derive(Debug, Parser)]
#[command(
    name = "skogai",
    version,
    about,
    propagate_version = true,
    disable_help_subcommand = true
)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalOpts,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print the usage spec (KDL) for this CLI
    ///
    /// The spec describes every built-in with its flags, arguments, effect, outputs (with JSON
    /// Schemas), exit codes and examples. External commands come in through a `mount`, which
    /// completion runs at TAB time; pass --all to write them out instead.
    Usage(usage::UsageArgs),

    /// Render the troff manpage to stdout
    #[command(hide = true)]
    Manpage(manpage::ManpageArgs),

    /// Print the active agent, the repo, and resolved SkogAI paths and settings
    ///
    /// Says where each value came from. Lists a fixed set of keys. It never prints other environment variables or secrets.
    Env(env::EnvArgs),

    /// Check SkogAI paths, tools, the hub's mise, submodules, secrets, shell, plugins, agent and extensions
    ///
    /// Looks at the SkogAI directories and the run log; the tools git, mise, usage and fnox; the
    /// hub's mise setup (config loaded, min_version, tools installed, and whether this skogai is
    /// the one mise installed); submodules; the fnox age
    /// key and `fnox check` (values are never printed); mise activation and skogai completion in
    /// this shell; whether Claude Code knows the skogai plugin marketplace and has its plugins
    /// up to date; the active agent (`SKOGAI_AGENT`); and the discovered extensions and their usage specs.
    ///
    /// The verdict is data, so a failed check still exits 0 unless --strict is given.
    ///
    /// --fix makes the simple repairs and then checks again: it makes the fnox age key private,
    /// sets `MISE_DEFAULT_CONFIG_FILENAME` for the next login, checks out missing submodules and
    /// installs missing hub tools. Anything else is listed as `manual`, with what to do. Without
    /// --fix, doctor changes nothing.
    Doctor(doctor::DoctorArgs),

    /// List built-in and discovered external skogai-* commands
    ///
    /// An external command is an executable named skogai-<name> in $SKOGAI_COMMANDS, in a
    /// commands/ directory of the local, config or system dir, or on PATH. The nearest one wins
    /// and built-ins always win. Its description and effect come from its own usage spec.
    Commands(commands::CommandsArgs),

    /// Read the append-only JSONL run event log
    ///
    /// Always prints JSONL, with or without --json, and never creates or changes the log.
    Log(log::LogArgs),

    /// Log Claude Code sessions and publish them to the run log
    ///
    /// The skogai-events plugin runs `skogai events hook` for every hook event.
    Events(events::EventsArgs),

    /// Find the Claude Code plugins that ship with this skogai
    ///
    /// The skogai marketplace runs `skogai plugin path` once per Claude Code session, so a
    /// plugin follows the installed skogai.
    Plugin(plugin::PluginArgs),

    /// Make modules, check them, and keep their usage specs in step
    ///
    /// A module is an extension in a commands/ directory: a folder of executables for plain
    /// verbs, or one argc script for a command with options, validation or completion.
    Module(module::ModuleArgs),

    /// Update skogai, the hub and every module that installs something
    ///
    /// In order, stopping at the first step that fails: `mise use --global` for skogai past
    /// mise's version cache and release-age hold; `git pull --ff-only` in the hub when its
    /// branch has an upstream; `git submodule update --init` for the hub's submodules not
    /// checked out yet; `mise install` in the hub; then `skogai <name> install` for every
    /// external command whose spec has an `install` verb. Without mise, run
    /// `scripts/install.sh` again instead.
    Update(update::UpdateArgs),

    /// Run the SmallHours CLI for game development and testing
    #[command(disable_help_flag = true, disable_version_flag = true)]
    Smallhours(smallhours::SmallhoursArgs),

    /// Print the help of a built-in or external command
    ///
    /// An external command's page is rendered from its usage spec, so it works even when the
    /// command has no --help of its own.
    Help(help::HelpArgs),

    /// Print completion candidates as `value:description`, for the `complete` nodes in the spec
    #[command(name = "__complete", hide = true)]
    Complete(complete::CompleteArgs),

    /// Dispatch to an external `skogai-<name>` executable
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

pub fn dispatch(cli: Cli) -> Result<ExitStatus, SkogaiError> {
    let output = Output::from_opts(&cli.global);
    let ctx = SkogaiContext::discover();

    match cli.command {
        Command::Usage(args) => usage::run(&args, &ctx),
        Command::Manpage(args) => manpage::run(&args),
        Command::Env(args) => env::run(&args, &ctx, &output),
        Command::Doctor(args) => doctor::run(&args, &ctx, &output),
        Command::Commands(args) => commands::run(&args, &ctx, &output),
        Command::Log(args) => log::run(&args, &ctx, &output),
        Command::Events(args) => events::run(&args, &ctx, &output),
        Command::Plugin(args) => plugin::run(&args),
        Command::Module(args) => module::run(&args, &ctx, &output),
        Command::Update(args) => update::run(&args, &ctx, &output),
        Command::Smallhours(args) => smallhours::run(&args),
        Command::Help(args) => help::run(&args, &ctx, &output),
        Command::Complete(args) => complete::run(&args, &ctx),
        Command::External(args) => ext::exec_external(&args, &ctx, &output),
    }
}
