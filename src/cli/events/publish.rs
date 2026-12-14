//! `skogai events publish` and `expand`: a session as one run in the run log, and back.
//!
//! The row shape is the contract in `.skogai/docs/run-log.md`.

use std::io::Write;
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use super::rows::{self, FromEnd};
use super::{ExpandArgs, PublishArgs, git, journal};
use crate::context::find_git_root;
use crate::error::SkogaiError;
use crate::output::{ColorChoice, GlobalOpts, Output};

/// Both the `module` of the runs and the `source` in their input.
const MODULE: &str = "skogai-events";

#[derive(Serialize)]
struct RunRow<'a> {
    run: &'a str,
    module: &'static str,
    revision: Option<&'a str>,
    ts: &'a Value,
    event: &'static str,
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    outcome: Option<&'a str>,
    input: Value,
}

/// For the hook: nothing on stderr, whatever was published.
pub fn silent() -> Output {
    Output::from_opts(&GlobalOpts {
        json: false,
        quiet: true,
        verbose: 0,
        color: ColorChoice::Never,
    })
}

pub fn publish(
    args: &PublishArgs,
    log: &Path,
    cwd: &Path,
    hub: &Path,
    output: &Output,
) -> Result<(), SkogaiError> {
    // The reference in the run log outlives links and this directory.
    let Ok(log) = log.canonicalize() else {
        return Err(SkogaiError::Runtime(format!(
            "no event log at {}",
            log.display()
        )));
    };
    let session = match &args.session {
        Some(session) => session.clone(),
        None => latest_session(&log).ok_or_else(|| {
            SkogaiError::Runtime(format!(
                "no row in {} has a session_id; pass --session",
                log.display()
            ))
        })?,
    };
    if !args.force && published(hub, &session) {
        return Err(SkogaiError::Runtime(format!(
            "session {session} is already in {}; --force to publish it again",
            hub.display()
        )));
    }

    let rows: Vec<Value> = session_rows(&log, &session)?
        .into_iter()
        .map(|(_, row)| row)
        .collect();
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Err(SkogaiError::Runtime(format!(
            "no rows for session {session} in {}",
            log.display()
        )));
    };
    let count = |names: &[&str]| {
        rows.iter()
            .filter(|row| row["event"].as_str().is_some_and(|e| names.contains(&e)))
            .count()
    };
    let prompts = count(&["UserPromptSubmit"]);
    if prompts == 0 && !args.force {
        output.warn(&format!(
            "session {session} has no prompt; not published (--force to publish it anyway)"
        ));
        return Ok(());
    }

    // The worktree the session ran in, which need not be this one.
    let ran_in = first["input"]["cwd"].as_str().map_or(cwd, Path::new);
    let worktree = find_git_root(ran_in).unwrap_or_else(|| ran_in.to_path_buf());
    let revision = git::head(&worktree);
    let goal = args.goal.clone().unwrap_or_else(|| {
        let prompt = rows
            .iter()
            .find(|row| row["event"] == "UserPromptSubmit")
            .and_then(|row| row["input"]["prompt"].as_str());
        journal::first_line(prompt.unwrap_or_default())
    });
    let outcome = args.outcome.as_deref().unwrap_or({
        if count(&["StopFailure"]) > 0 {
            "failed"
        } else {
            "done"
        }
    });
    let failures = count(&["StopFailure", "PostToolUseFailure"]);
    let verdict = if failures > 0 {
        format!("{failures} failures")
    } else {
        "ok".to_string()
    };
    let row = |event, ts, outcome, input| RunRow {
        run: &session,
        module: MODULE,
        revision: revision.as_deref(),
        ts,
        event,
        id: uuid::Uuid::new_v4().to_string(),
        outcome,
        input,
    };
    let (from, to) = (&first["ts"], &last["ts"]);
    let run = [
        row(
            "start",
            from,
            None,
            json!({"source": MODULE, "worktree": worktree}),
        ),
        row(
            "end",
            to,
            Some(outcome),
            json!({
                "source": MODULE,
                "goal": goal,
                "verdict": verdict,
                "prompts": prompts,
                "tool_uses": count(&["PostToolUse", "PostToolUseFailure"]),
                "ref": {
                    "log": log,
                    "session_id": session,
                    "from": from,
                    "to": to,
                    "rows": rows.len(),
                },
            }),
        ),
    ];

    if args.dry_run {
        for row in &run {
            output.print_jsonl_line(row)?;
        }
        return Ok(());
    }
    rows::append(hub, &run)?;
    output.warn(&format!("published session {session} to {}", hub.display()));
    Ok(())
}

pub fn expand(args: &ExpandArgs, hub: &Path) -> Result<(), SkogaiError> {
    let ends: Vec<Value> = rows::containing(hub, MODULE)
        .map_err(|e| SkogaiError::Usage(format!("cannot read {}: {e}", hub.display())))?
        .into_iter()
        .map(|(_, row)| row)
        .filter(|row| row["event"] == "end" && row["module"] == MODULE)
        .collect();
    let mut runs: Vec<&str> = ends
        .iter()
        .filter_map(|row| row["run"].as_str())
        .filter(|run| run.starts_with(&args.run))
        .collect();
    runs.sort_unstable();
    runs.dedup();
    let run = match runs.as_slice() {
        [] => return Err(SkogaiError::Usage(format!("no such run: {}", args.run))),
        [run] => *run,
        _ if runs.contains(&args.run.as_str()) => args.run.as_str(),
        _ => return Err(SkogaiError::Usage(format!("ambiguous run: {}", args.run))),
    };
    // A session published again with --force has several end rows; the last one is right.
    let reference = ends
        .iter()
        .rev()
        .find(|row| row["run"] == run)
        .map(|row| &row["input"]["ref"])
        .expect("`run` comes from one of these rows");
    let log = Path::new(reference["log"].as_str().unwrap_or_default());
    if !log.is_file() {
        return Err(SkogaiError::Runtime(format!(
            "the detailed log is gone: {}",
            log.display()
        )));
    }
    let session = reference["session_id"].as_str().unwrap_or(run);
    let mut stdout = std::io::stdout().lock();
    for (line, _) in session_rows(log, session)? {
        writeln!(stdout, "{line}").map_err(|source| SkogaiError::Io { path: None, source })?;
    }
    Ok(())
}

fn session_rows(log: &Path, session: &str) -> Result<Vec<(String, Value)>, SkogaiError> {
    let mut rows = rows::containing(log, session).map_err(|e| SkogaiError::io(log, e))?;
    rows.retain(|(_, row)| row["input"]["session_id"] == session);
    Ok(rows)
}

fn latest_session(log: &Path) -> Option<String> {
    FromEnd::open(log).ok()?.find_map(|line| {
        let row: Value = serde_json::from_str(&line).ok()?;
        let session = row["input"]["session_id"].as_str()?;
        (!session.is_empty()).then(|| session.to_string())
    })
}

fn published(hub: &Path, session: &str) -> bool {
    // A run log that is not there yet has nothing in it.
    rows::containing(hub, session)
        .unwrap_or_default()
        .iter()
        .any(|(_, row)| row["run"] == session && row["event"] == "end")
}
