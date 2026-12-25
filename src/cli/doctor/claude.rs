//! Claude Code knows the marketplace that skogai's plugins come from, and the installed ones
//! follow this skogai.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::{CheckItem, CheckStatus};
use crate::cli::plugin::{MARKETPLACE, MARKETPLACE_REPO, shipped_version};

/// No checks without Claude Code. `config_dir` is `$CLAUDE_CONFIG_DIR` or `~/.claude`.
pub(super) fn checks(claude_bin: Option<&Path>, config_dir: Option<&Path>) -> Vec<CheckItem> {
    let (Some(_), Some(config_dir)) = (claude_bin, config_dir) else {
        return Vec::new();
    };
    let file = config_dir.join("plugins/known_marketplaces.json");
    let known = fs::read_to_string(&file).unwrap_or_default();
    let (status, detail) = evaluate(&known);
    let mut checks = vec![CheckItem {
        name: "claude_marketplace".to_string(),
        category: "claude",
        required: false,
        status,
        detail,
    }];
    let file = config_dir.join("plugins/installed_plugins.json");
    let installed = fs::read_to_string(&file).unwrap_or_default();
    // A debug build ships the checkout's plugins, which Claude Code does not install from.
    let shipped = |name: &str| {
        (!cfg!(debug_assertions))
            .then(|| shipped_version(name))
            .flatten()
    };
    if let Some((status, detail)) = evaluate_plugins(&installed, shipped) {
        checks.push(CheckItem {
            name: "claude_plugins".to_string(),
            category: "claude",
            required: false,
            status,
            detail,
        });
    }
    checks
}

/// `None` when no skogai plugin is installed. An install without a `sourceCommand` was made
/// before the marketplace ran `skogai plugin path`, and Claude Code never updates it by itself.
/// `shipped` gives the version of a plugin that comes with this skogai, when that is known.
fn evaluate_plugins(
    installed_plugins: &str,
    shipped: impl Fn(&str) -> Option<String>,
) -> Option<(CheckStatus, String)> {
    let installed: Value = serde_json::from_str(installed_plugins).unwrap_or_default();
    let mut current = Vec::new();
    let mut stale = Vec::new();
    for (id, installs) in installed["plugins"].as_object()? {
        let Some((name, MARKETPLACE)) = id.rsplit_once('@') else {
            continue;
        };
        for install in installs.as_array().into_iter().flatten() {
            let project = install["projectPath"].as_str();
            // Claude Code keeps the entry of a project that was deleted.
            if project.is_some_and(|dir| !Path::new(dir).is_dir()) {
                continue;
            }
            let version = install["version"].as_str().unwrap_or("unknown");
            let scope = install["scope"].as_str().unwrap_or("user");
            let follows = install["sourceCommand"].is_string();
            // Claude Code appends a content hash: 0.15.0-36cc1b33a8f4.
            let same = shipped(name).is_none_or(|shipped| {
                version
                    .strip_prefix(shipped.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
            });
            if follows && same {
                current.push(format!("{name} {version} ({scope})"));
            } else {
                let place = project.map_or_else(String::new, |dir| format!(" in {dir}"));
                stale.push(format!(
                    "{name} {version} is out of date; \
                     run{place}: claude plugin update {id} --scope {scope}"
                ));
            }
        }
    }
    if !stale.is_empty() {
        let detail = format!("{}; then restart Claude Code", stale.join("; "));
        Some((CheckStatus::Warn, detail))
    } else if current.is_empty() {
        None
    } else {
        Some((CheckStatus::Ok, current.join(", ")))
    }
}

fn evaluate(known_marketplaces: &str) -> (CheckStatus, String) {
    let known: Value = serde_json::from_str(known_marketplaces).unwrap_or_default();
    if known.get(MARKETPLACE).is_some() {
        (
            CheckStatus::Ok,
            format!("Claude Code knows the {MARKETPLACE} plugin marketplace"),
        )
    } else {
        (
            CheckStatus::Warn,
            format!(
                "Claude Code does not know the {MARKETPLACE} plugin marketplace; \
                 run: claude plugin marketplace add {MARKETPLACE_REPO}"
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn marketplace_is_known_or_the_fix_is_named() {
        let (status, _) = evaluate(r#"{"skogai":{"source":{"repo":"skogai/cli"}}}"#);
        assert_eq!(status, CheckStatus::Ok);
        for missing in ["", "{", "{}", r#"{"other":{}}"#] {
            let (status, detail) = evaluate(missing);
            assert_eq!(status, CheckStatus::Warn);
            assert!(detail.contains("claude plugin marketplace add skogai/cli"));
        }
    }

    #[test]
    fn stale_plugins_are_named_with_their_update_command() {
        let project = tempfile::tempdir().unwrap();
        let dir = project.path().to_str().unwrap();
        let check = |install: Value, shipped: Option<&str>| {
            let file = json!({"plugins": {
                "skogai-events@skogai": [install],
                "other@elsewhere": [{"scope": "user", "version": "1.0.0"}],
            }});
            evaluate_plugins(&file.to_string(), |_| shipped.map(str::to_string))
        };
        let command = "skogai plugin path skogai-events";

        // Installed before the marketplace ran a command: stale whatever the version is.
        let old = json!({"scope": "project", "projectPath": dir, "version": "0.14.1"});
        for shipped in [None, Some("0.14.1")] {
            let (status, detail) = check(old.clone(), shipped).unwrap();
            assert_eq!(status, CheckStatus::Warn);
            assert!(detail.contains(&format!(
                "run in {dir}: claude plugin update skogai-events@skogai --scope project"
            )));
        }

        let new =
            json!({"scope": "user", "version": "0.15.0-36cc1b33a8f4", "sourceCommand": command});
        for (shipped, expected) in [
            (None, CheckStatus::Ok),
            (Some("0.15.0"), CheckStatus::Ok),
            (Some("0.15.1"), CheckStatus::Warn),
            (Some("0.15"), CheckStatus::Warn),
        ] {
            let (status, detail) = check(new.clone(), shipped).unwrap();
            assert_eq!(status, expected, "{shipped:?}: {detail}");
        }

        // A deleted project, and no skogai plugin at all.
        let gone = json!({"scope": "project", "projectPath": "/nonexistent/x", "version": "0.1.0"});
        assert!(check(gone, None).is_none());
        for none in ["", "{", "{}", r#"{"plugins":{"other@elsewhere":[{}]}}"#] {
            assert!(evaluate_plugins(none, |_| None).is_none(), "{none}");
        }
    }
}
