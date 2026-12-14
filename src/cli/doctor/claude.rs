//! Claude Code knows the marketplace that skogai's plugins come from.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::{CheckItem, CheckStatus};
use crate::cli::plugin::{MARKETPLACE, MARKETPLACE_REPO};

/// No checks without Claude Code. `config_dir` is `$CLAUDE_CONFIG_DIR` or `~/.claude`.
pub(super) fn checks(claude_bin: Option<&Path>, config_dir: Option<&Path>) -> Vec<CheckItem> {
    let (Some(_), Some(config_dir)) = (claude_bin, config_dir) else {
        return Vec::new();
    };
    let file = config_dir.join("plugins/known_marketplaces.json");
    let known = fs::read_to_string(&file).unwrap_or_default();
    let (status, detail) = evaluate(&known);
    vec![CheckItem {
        name: "claude_marketplace".to_string(),
        category: "claude",
        required: false,
        status,
        detail,
    }]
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
}
