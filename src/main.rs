use clap::{CommandFactory, Parser, Subcommand};

/// The SkogAI command line.
#[derive(Parser)]
#[command(name = "skogai", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the usage spec (KDL) for this CLI. See https://usage.jdx.dev
    Usage,
}

fn main() {
    match Cli::parse().command {
        Command::Usage => print!("{}", usage::Spec::from(&Cli::command())),
    }
}
