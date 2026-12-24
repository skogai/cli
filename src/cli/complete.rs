//! `skogai __complete <kind>`: candidates for the `complete` nodes in the usage spec.
//!
//! One `value:description` per line, which is what `descriptions=#true` reads. Runs at every
//! TAB, so it stays read-only, and a log it cannot read means no candidates, not an error.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use clap::{Args, ValueEnum};

use crate::cli::{commands, log, module, plugin};
use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CompleteKind {
    /// What the argc module --module offers for the last word
    Argc,
    /// Active modules that are argc scripts
    ArgcModules,
    /// Built-in and active external commands
    Commands,
    /// Module names in the run log
    Modules,
    /// Run outcomes in the run log
    Outcomes,
    /// Claude Code plugins that ship with this binary
    Plugins,
    /// Run IDs in the run log, newest first
    Runs,
}

#[derive(Debug, Args)]
pub struct CompleteArgs {
    /// What to list
    #[arg(value_enum)]
    pub kind: CompleteKind,

    /// Only count runs of this module; for `argc`, the module to ask
    #[arg(long, value_name = "MODULE")]
    pub module: Option<String>,

    /// The command line being completed, searched for `--log FILE`
    #[arg(last = true, value_name = "WORDS")]
    pub words: Vec<String>,
}

/// The `--log` value on the command line being completed, if it has one.
fn log_flag(words: &[String]) -> Option<PathBuf> {
    words.iter().enumerate().find_map(|(i, word)| {
        if word == "--log" {
            words.get(i + 1).map(PathBuf::from)
        } else {
            word.strip_prefix("--log=").map(PathBuf::from)
        }
    })
}

fn candidates(args: &CompleteArgs, ctx: &SkogaiContext) -> Vec<(String, String)> {
    if args.kind == CompleteKind::Commands {
        let path_env = std::env::var_os("PATH");
        return commands::build_report(ctx, path_env.as_deref())
            .commands
            .into_iter()
            .filter(|c| !c.shadowed)
            .map(|c| (c.name, c.description.unwrap_or_default()))
            .collect();
    }

    if args.kind == CompleteKind::Plugins {
        return plugin::names()
            .into_iter()
            .map(|name| (name, String::new()))
            .collect();
    }

    if args.kind == CompleteKind::ArgcModules {
        return module::names(ctx);
    }

    if args.kind == CompleteKind::Argc {
        let name = args.module.as_deref().unwrap_or_default();
        return module::complete(ctx, name, &args.words);
    }

    let flag = log_flag(&args.words);
    let mut runs = log::read_summaries(&log::resolve_log_path(flag.as_deref(), ctx));
    runs.retain(|r| args.module.is_none() || r.module == args.module);
    let outcome = |r: &log::RunSummary| r.outcome.clone().unwrap_or_else(|| "interrupted".into());
    if args.kind == CompleteKind::Runs {
        return runs
            .iter()
            .rev()
            .map(|r| {
                let about = [r.module.clone(), Some(outcome(r)), r.started.clone()];
                let about: Vec<String> = about.into_iter().flatten().collect();
                (r.run.clone(), about.join(", "))
            })
            .collect();
    }

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for run in &runs {
        let key = match args.kind {
            CompleteKind::Modules => run.module.clone(),
            _ => Some(outcome(run)),
        };
        if let Some(key) = key {
            *counts.entry(key).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .map(|(value, n)| (value, format!("{n} run{}", if n == 1 { "" } else { "s" })))
        .collect()
}

pub fn run(args: &CompleteArgs, ctx: &SkogaiContext) -> Result<ExitStatus, SkogaiError> {
    let mut stdout = std::io::stdout().lock();
    for (value, about) in candidates(args, ctx) {
        // A bare `:` ends the value, and a candidate is one line.
        let value = value.replace(':', "\\:");
        let about = about.lines().next().unwrap_or_default().replace(':', "\\:");
        writeln!(stdout, "{value}:{about}").map_err(|e| SkogaiError::Io {
            path: None,
            source: e,
        })?;
    }
    Ok(ExitStatus::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_log_flag_in_both_spellings() {
        let words = |s: &str| s.split(' ').map(str::to_string).collect::<Vec<_>>();
        assert_eq!(
            log_flag(&words("skogai log --log a.jsonl show")),
            Some("a.jsonl".into())
        );
        assert_eq!(
            log_flag(&words("skogai log --log=b.jsonl show")),
            Some("b.jsonl".into())
        );
        assert_eq!(log_flag(&words("skogai log show")), None);
    }
}
