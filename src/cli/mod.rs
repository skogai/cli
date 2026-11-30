pub mod commands;
pub mod doctor;
pub mod env;
pub mod log;
pub mod manpage;
pub mod usage;

use std::ffi::OsString;

use ::usage::spec::effect::SpecCommandEffect;
use ::usage::spec::exit_code::SpecExitCode;
use clap::{CommandFactory, Parser, Subcommand};

use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::ext;
use crate::output::{GlobalOpts, Output};

/// The SkogAI command-line entrypoint.
#[derive(Debug, Parser)]
#[command(name = "skogai", version, about, propagate_version = true)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalOpts,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print the usage spec (KDL) for this CLI
    Usage(usage::UsageArgs),

    /// Render the troff manpage to stdout
    #[command(hide = true)]
    Manpage(manpage::ManpageArgs),

    /// Print resolved SkogAI paths and non-secret settings with source attribution
    Env(env::EnvArgs),

    /// Check SkogAI paths, toolchain binaries, and discovered external commands
    Doctor(doctor::DoctorArgs),

    /// List built-in and discovered external skogai-* commands
    Commands(commands::CommandsArgs),

    /// Read the append-only JSONL run event log
    Log(log::LogArgs),

    /// Dispatch to an external `skogai-<name>` executable
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

/// Build the canonical `usage::Spec` for `skogai`, enriched with metadata clap cannot express.
#[must_use]
pub fn build_usage_spec() -> ::usage::Spec {
    let mut spec = ::usage::Spec::from(&Cli::command());
    spec.repository = Some(env!("CARGO_PKG_REPOSITORY").to_string());
    spec.license = Some(env!("CARGO_PKG_LICENSE").to_string());
    if spec.cmd.help == spec.about {
        spec.cmd.help = None;
    }
    spec.exit_codes = vec![
        SpecExitCode::new(0, "Success, or pure check produced a verdict"),
        SpecExitCode::new(1, "Runtime or tool error"),
        SpecExitCode::new(2, "Usage error, bad arguments, or unknown command"),
        SpecExitCode::new(3, "Policy, contract, or strict check rejection"),
        SpecExitCode::new(4, "Filesystem IO or atomic apply failure"),
    ];

    // Ensure environment variable bindings are reflected in the usage spec and manpage.
    if let Some(json_flag) = spec.cmd.flags.iter_mut().find(|f| f.name == "json") {
        json_flag.env = Some("SKOGAI_JSON".to_string());
    }

    // Mark all read-only built-ins with `effect="read"` for `usage mcp` and agents.
    for name in ["usage", "manpage", "env", "doctor", "commands", "log"] {
        if let Some(cmd) = spec.cmd.subcommands.get_mut(name) {
            cmd.effect = Some(SpecCommandEffect::Read);
        }
    }
    if let Some(log_cmd) = spec.cmd.subcommands.get_mut("log") {
        if let Some(log_flag) = log_cmd.flags.iter_mut().find(|f| f.name == "log") {
            log_flag.env = Some("SKOGAI_LOG".to_string());
        }
        for sub in ["runs", "show"] {
            if let Some(subcmd) = log_cmd.subcommands.get_mut(sub) {
                subcmd.effect = Some(SpecCommandEffect::Read);
            }
        }
    }

    // External `skogai-<name>` commands describe themselves; completion resolves them at TAB
    // time through this mount, so the signed release spec never needs to know them.
    let mut mount = ::usage::SpecMount::new(crate::extspec::MOUNT_RUN);
    mount.synopsis = Some(crate::extspec::MOUNT_SYNOPSIS.to_string());
    spec.cmd.mounts.push(mount);

    spec
}

pub fn dispatch(cli: Cli) -> Result<ExitStatus, SkogaiError> {
    let output = Output::from_opts(&cli.global);
    let ctx = SkogaiContext::discover();

    match cli.command {
        Command::Usage(args) => usage::run(&args, &output),
        Command::Manpage(args) => manpage::run(&args),
        Command::Env(args) => env::run(&args, &ctx, &output),
        Command::Doctor(args) => doctor::run(&args, &ctx, &output),
        Command::Commands(args) => commands::run(&args, &ctx, &output),
        Command::Log(args) => log::run(&args, &ctx, &output),
        Command::External(args) => ext::exec_external(&args, &ctx),
    }
}
