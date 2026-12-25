//! What a hook does to the repo: state files and git steps. Both are off by default.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use super::settings::Settings;
use crate::error::SkogaiError;

/// Run a command whose output belongs on stderr: what a hook prints on stdout can end up in
/// Claude's context.
fn succeeds(program: &str, root: &Path, args: &[&OsStr]) -> bool {
    Command::new(program)
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(std::io::stderr())
        .status()
        .is_ok_and(|status| status.success())
}

fn output(program: &str, root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new(program)
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

/// The commit a worktree is on.
pub fn head(root: &Path) -> Option<String> {
    let out = output("git", root, &["rev-parse", "HEAD"])?;
    Some(String::from_utf8_lossy(&out).trim().to_string())
}

/// Write the repo's state as diff files: unstaged, staged, and everything since the default
/// branch. Without `wt`, or outside a repo it manages, the last one is empty.
pub fn write_state(root: &Path, dir: &Path) -> Result<(), SkogaiError> {
    fs::create_dir_all(dir).map_err(|e| SkogaiError::io(dir, e))?;
    // The directory ignores itself, so staging never picks the files up.
    let ignore = dir.join(".gitignore");
    if !ignore.is_file() {
        fs::write(&ignore, "*\n").map_err(|e| SkogaiError::io(&ignore, e))?;
    }
    for (name, program, args) in [
        ("git-diff", "git", &["diff"][..]),
        ("git-diff-cached", "git", &["diff", "--cached"]),
        ("wt-step-diff", "wt", &["step", "diff"]),
    ] {
        let file = dir.join(name);
        let diff = output(program, root, args);
        if diff.is_none() && program == "git" {
            return Err(SkogaiError::Runtime(format!(
                "git {} failed in {}",
                args.join(" "),
                root.display()
            )));
        }
        fs::write(&file, diff.unwrap_or_default()).map_err(|e| SkogaiError::io(&file, e))?;
    }
    Ok(())
}

/// With `commit_journal` on: commit only `path`, leaving the rest of the index alone. `None` when there was nothing to
/// commit: no file, a file outside the repo, one the repo ignores, or no change.
pub fn commit_journal(root: &Path, path: &Path) -> Option<&'static str> {
    const FAILED: &str = "journal commit (failed)";
    let rel = path.strip_prefix(root).ok().filter(|_| path.exists())?;
    let rel = rel.as_os_str();
    let run = |args: &[&str]| {
        let mut args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
        args.extend([OsStr::new("--"), rel]);
        succeeds("git", root, &args)
    };
    // `git add` refuses an ignored file. A tracked one never counts as ignored here.
    if run(&["check-ignore", "-q"]) {
        return None;
    }
    if !run(&["add"]) {
        return Some(FAILED);
    }
    if run(&["diff", "--cached", "--quiet"]) {
        return None;
    }
    if run(&["commit", "-q", "--only", "-m", "skogai-events: journal"]) {
        Some("committed journal")
    } else {
        Some(FAILED)
    }
}

/// Run the steps switched on for `when` (`stop` or `prompt`): stage, commit, merge, in that
/// order. A failed step is named as failed and never fails the hook.
pub fn steps<F: Fn(&str) -> Option<String>>(
    root: &Path,
    when: &str,
    settings: &Settings<F>,
) -> Vec<String> {
    let mut done = Vec::new();
    let mut run = |label: &str, program: &str, args: &[&str]| {
        let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
        let failed = if succeeds(program, root, &args) {
            ""
        } else {
            " (failed)"
        };
        done.push(format!("{label}{failed}"));
    };
    if settings.on(&format!("stage_on_{when}")) {
        run("git add -A", "git", &["add", "-A"]);
    }
    if settings.on(&format!("commit_on_{when}"))
        && output("git", root, &["status", "--porcelain"]).is_some_and(|out| !out.is_empty())
    {
        run("wt step commit", "wt", &["step", "commit"]);
    }
    if settings.on(&format!("merge_on_{when}")) {
        // Keep the worktree: the session is running in it.
        run("wt merge", "wt", &["merge", "--no-remove"]);
    }
    done
}
