//! Submodule check for `skogai doctor`: every `.gitmodules` entry is checked out.

use std::path::Path;

use super::{CheckItem, CheckStatus};

const NAME: &str = "submodules";

fn item(required: bool, status: CheckStatus, detail: impl Into<String>) -> CheckItem {
    CheckItem {
        name: NAME.to_string(),
        category: "git",
        required,
        status,
        detail: detail.into(),
    }
}

/// The submodule check, or nothing when the hub has no `.gitmodules`.
#[must_use]
pub fn checks(hub_dir: Option<&Path>, git_bin: Option<&Path>) -> Vec<CheckItem> {
    let Some(hub) = hub_dir.filter(|h| h.join(".gitmodules").is_file()) else {
        return Vec::new();
    };
    let Some(git) = git_bin else {
        return vec![item(false, CheckStatus::Warn, "skipped: git not on PATH")];
    };
    vec![
        match super::run_capture(git, &["submodule", "status"], hub) {
            Ok(stdout) => evaluate_status(&stdout),
            Err(err) => item(
                true,
                CheckStatus::Fail,
                format!("`git submodule status` failed: {err}"),
            ),
        },
    ]
}

/// Submodules that are not checked out, by path.
pub(super) fn uninitialised(hub: &Path, git: &Path) -> Vec<String> {
    super::run_capture(git, &["submodule", "status"], hub)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with('-'))
        .map(|line| submodule_path(line).to_string())
        .collect()
}

/// The path in a `git submodule status` line: `<flag><sha> <path>[ (<describe>)]`.
fn submodule_path(line: &str) -> &str {
    let rest = line.get(1..).unwrap_or("");
    let path = rest.split_once(' ').map_or("", |(_, p)| p);
    let path = match path.rfind(" (") {
        Some(i) if path.ends_with(')') => &path[..i],
        _ => path,
    };
    if path.is_empty() { "?" } else { path }
}

/// Read `git submodule status`: `-` not initialised, `U` merge conflict,
/// `+` checked out at a commit other than the one the hub records.
fn evaluate_status(stdout: &str) -> CheckItem {
    let mut missing = Vec::new();
    let mut conflicted = Vec::new();
    let mut moved = Vec::new();
    let mut total = 0;
    for line in stdout.lines().filter(|l| !l.trim().is_empty()) {
        total += 1;
        let path = submodule_path(line).to_string();
        match line.chars().next() {
            Some('-') => missing.push(path),
            Some('U') => conflicted.push(path),
            Some('+') => moved.push(path),
            _ => {}
        }
    }
    if !missing.is_empty() || !conflicted.is_empty() {
        let mut parts = Vec::new();
        if !missing.is_empty() {
            parts.push(format!("not initialised: {}", missing.join(", ")));
        }
        if !conflicted.is_empty() {
            parts.push(format!("merge conflict: {}", conflicted.join(", ")));
        }
        item(
            true,
            CheckStatus::Fail,
            format!(
                "{}; run `git submodule update --init --recursive`",
                parts.join("; ")
            ),
        )
    } else if !moved.is_empty() {
        item(
            false,
            CheckStatus::Warn,
            format!(
                "not at the hub's recorded commit: {}; commit the new gitlink or run `git submodule update`",
                moved.join(", ")
            ),
        )
    } else {
        item(
            true,
            CheckStatus::Ok,
            format!("{total} submodules checked out"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "1111111111111111111111111111111111111111";

    #[test]
    fn status_prefixes() {
        let ok = format!(" {A} .skogai/src/mise (heads/main)\n {A} .skogai/src/cli (v0.1.2)\n");
        let c = evaluate_status(&ok);
        assert_eq!(c.status, CheckStatus::Ok);
        assert!(c.detail.starts_with("2 "), "{}", c.detail);

        let missing = format!(" {A} .skogai/src/mise (heads/main)\n-{A} .skogai/src/cli\n");
        let m = evaluate_status(&missing);
        assert_eq!(m.status, CheckStatus::Fail);
        assert!(m.detail.contains(".skogai/src/cli"), "{}", m.detail);
        assert!(!m.detail.contains(".skogai/src/mise"), "{}", m.detail);

        let spaced = format!("-{A} src/my dep\n");
        let d = evaluate_status(&spaced).detail;
        assert!(d.contains("not initialised: src/my dep;"), "{d}");
        assert_eq!(
            submodule_path(&format!(" {A} src/my dep (heads/main)")),
            "src/my dep"
        );

        let conflict = format!("U{A} .skogai/src/cli\n");
        assert_eq!(evaluate_status(&conflict).status, CheckStatus::Fail);

        let moved = format!("+{A} .skogai/src/cli (v0.1.3)\n");
        let w = evaluate_status(&moved);
        assert_eq!(w.status, CheckStatus::Warn);
        assert!(w.detail.contains(".skogai/src/cli"), "{}", w.detail);
    }

    #[test]
    fn no_gitmodules_means_no_check() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(checks(None, None).is_empty());
        assert!(checks(Some(tmp.path()), None).is_empty());
        std::fs::write(tmp.path().join(".gitmodules"), "").unwrap();
        let c = checks(Some(tmp.path()), None);
        assert_eq!(c[0].status, CheckStatus::Warn);
    }
}
