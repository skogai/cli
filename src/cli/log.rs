use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use crate::context::SkogaiContext;
use crate::error::{ExitStatus, SkogaiError};
use crate::output::Output;

#[derive(Debug, Args)]
pub struct LogArgs {
    /// JSONL event log file (defaults to $SKOGAI_STATE_DIR/run.jsonl)
    #[arg(long, global = true, env = "SKOGAI_LOG", value_name = "FILE")]
    pub log: Option<PathBuf>,

    #[command(subcommand)]
    pub command: LogCommand,
}

#[derive(Debug, Subcommand)]
pub enum LogCommand {
    /// One compact JSON object per run in first-seen order
    Runs(LogRunsArgs),

    /// Print the raw JSONL events of one run (by full ID or unique prefix)
    Show(LogShowArgs),
}

#[derive(Debug, Args)]
pub struct LogRunsArgs {
    /// Filter runs by outcome (repeatable; use "interrupted" for runs without an end event)
    #[arg(long, value_name = "OUTCOME")]
    pub status: Vec<String>,

    /// Filter runs by module name
    #[arg(long, value_name = "MODULE")]
    pub module: Option<String>,

    /// Show at most the last N matching runs
    #[arg(long, value_name = "N")]
    pub limit: Option<usize>,
}

#[derive(Debug, Args)]
pub struct LogShowArgs {
    /// Full run ID or unique prefix
    #[arg(value_name = "RUN")]
    pub run: String,
}

/// Summary object emitted per run by `skogai log runs`.
///
/// Field order matches the `skogai-runner` contract (`tests/log.bats`):
/// `run`, `module`, `revision`, `started`, `ended`, `outcome`, `verdict`, `changed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RunSummary {
    pub run: String,
    pub module: Option<String>,
    pub revision: Option<String>,
    pub started: Option<String>,
    pub ended: Option<String>,
    pub outcome: Option<String>,
    pub verdict: Option<String>,
    pub changed: Vec<String>,
}

struct ParsedLine {
    raw: String,
    run_id: String,
    obj: serde_json::Map<String, Value>,
}

struct LoadedLog {
    lines: Vec<ParsedLine>,
    skipped: usize,
}

pub(crate) fn resolve_log_path(flag: Option<&Path>, ctx: &SkogaiContext) -> PathBuf {
    match flag {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => ctx.log_file.path.clone(),
    }
}

/// Open and parse the log read-only without ever creating missing files or directories.
/// Returns `Ok(None)` when the log file does not exist.
fn load_log(path: &Path) -> Result<Option<LoadedLog>, SkogaiError> {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => {
            return Err(SkogaiError::Usage(format!(
                "cannot read log: {}",
                path.display()
            )));
        }
    };

    if !meta.is_file() {
        return Err(SkogaiError::Usage(format!(
            "cannot read log: {}",
            path.display()
        )));
    }

    let file = File::open(path)
        .map_err(|_| SkogaiError::Usage(format!("cannot read log: {}", path.display())))?;
    let reader = BufReader::new(file);

    let mut lines = Vec::new();
    let mut skipped = 0usize;

    for raw_res in reader.lines() {
        let raw = raw_res
            .map_err(|_| SkogaiError::Usage(format!("cannot read log: {}", path.display())))?;
        match serde_json::from_str::<Value>(&raw) {
            Ok(Value::Object(obj)) => {
                if let Some(run_id) = obj.get("run").and_then(Value::as_str).map(str::to_string) {
                    lines.push(ParsedLine { raw, run_id, obj });
                } else {
                    skipped += 1;
                }
            }
            _ => {
                skipped += 1;
            }
        }
    }

    Ok(Some(LoadedLog { lines, skipped }))
}

/// Every run in the log for completion: an unreadable or missing log has none.
pub(crate) fn read_summaries(path: &Path) -> Vec<RunSummary> {
    match load_log(path) {
        Ok(Some(loaded)) => summarize_runs(&loaded.lines),
        _ => Vec::new(),
    }
}

fn summarize_runs(lines: &[ParsedLine]) -> Vec<RunSummary> {
    let mut order: Vec<String> = Vec::new();
    let mut by_run: HashMap<String, Vec<&serde_json::Map<String, Value>>> = HashMap::new();

    for entry in lines {
        by_run
            .entry(entry.run_id.clone())
            .or_insert_with(|| {
                order.push(entry.run_id.clone());
                Vec::new()
            })
            .push(&entry.obj);
    }

    order
        .into_iter()
        .map(|run_id| {
            let events = &by_run[&run_id];
            let first = events[0];
            let end = events
                .iter()
                .rev()
                .find(|ev| ev.get("event").and_then(Value::as_str) == Some("end"))
                .copied();

            let ended = end.and_then(|e| str_field(e, "ts"));
            let outcome = end.and_then(|e| str_field(e, "outcome"));
            let end_input = end.and_then(|e| e.get("input")).and_then(Value::as_object);
            let verdict = end_input.and_then(|inp| str_field(inp, "verdict"));
            let changed = end_input
                .and_then(|inp| inp.get("changed"))
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();

            RunSummary {
                run: run_id,
                module: str_field(first, "module"),
                revision: str_field(first, "revision"),
                started: str_field(first, "ts"),
                ended,
                outcome,
                verdict,
                changed,
            }
        })
        .collect()
}

fn str_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key).and_then(Value::as_str).map(str::to_string)
}

fn emit_skipped_warning(output: &Output, skipped: usize, path: &Path) {
    if skipped > 0 {
        output.warn(&format!(
            "skipped {skipped} unreadable lines: {}",
            path.display()
        ));
    }
}

pub fn run(
    args: &LogArgs,
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    let path = resolve_log_path(args.log.as_deref(), ctx);

    match &args.command {
        LogCommand::Runs(run_args) => run_runs(&path, run_args, output),
        LogCommand::Show(show_args) => run_show(&path, show_args, output),
    }
}

fn run_runs(path: &Path, args: &LogRunsArgs, output: &Output) -> Result<ExitStatus, SkogaiError> {
    let Some(loaded) = load_log(path)? else {
        return Ok(ExitStatus::Ok);
    };

    let mut summaries = summarize_runs(&loaded.lines);

    if !args.status.is_empty() {
        summaries.retain(|s| {
            let effective = s.outcome.as_deref().unwrap_or("interrupted");
            args.status
                .iter()
                .any(|wanted| wanted == effective || (s.outcome.is_none() && wanted == "null"))
        });
    }

    if let Some(ref module_filter) = args.module {
        summaries.retain(|s| s.module.as_deref() == Some(module_filter.as_str()));
    }

    if let Some(limit) = args.limit
        && summaries.len() > limit
    {
        let start = summaries.len() - limit;
        summaries.drain(0..start);
    }

    for summary in &summaries {
        output.print_jsonl_line(summary)?;
    }

    emit_skipped_warning(output, loaded.skipped, path);
    Ok(ExitStatus::Ok)
}

fn run_show(path: &Path, args: &LogShowArgs, output: &Output) -> Result<ExitStatus, SkogaiError> {
    let loaded = load_log(path)?;
    let Some(loaded) = loaded else {
        return Err(SkogaiError::Usage(format!("no such run: {}", args.run)));
    };

    // Collect distinct run IDs in first-seen order.
    let mut distinct: Vec<&str> = Vec::new();
    for entry in &loaded.lines {
        if !distinct.contains(&entry.run_id.as_str()) {
            distinct.push(entry.run_id.as_str());
        }
    }

    let matched = if distinct.contains(&args.run.as_str()) {
        args.run.as_str()
    } else {
        let prefixes: Vec<&str> = distinct
            .iter()
            .copied()
            .filter(|id| id.starts_with(&args.run))
            .collect();
        match prefixes.as_slice() {
            [] => return Err(SkogaiError::Usage(format!("no such run: {}", args.run))),
            [single] => *single,
            _ => {
                return Err(SkogaiError::Usage(format!("ambiguous run: {}", args.run)));
            }
        }
    };

    let mut stdout = std::io::stdout().lock();
    for entry in &loaded.lines {
        if entry.run_id == matched {
            writeln!(stdout, "{}", entry.raw).map_err(|e| SkogaiError::Io {
                path: None,
                source: e,
            })?;
        }
    }

    emit_skipped_warning(output, loaded.skipped, path);
    Ok(ExitStatus::Ok)
}
