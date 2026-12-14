//! The plugin's settings: the `userConfig` options in its plugin.json.
//!
//! Claude Code exports them to hooks as `CLAUDE_PLUGIN_OPTION_<KEY>`, but only the ones the
//! user has set, so the defaults here are the real ones and have to match plugin.json.

use std::path::{Path, PathBuf};

pub struct Settings<F> {
    get: F,
}

impl<F: Fn(&str) -> Option<String>> Settings<F> {
    pub const fn new(get: F) -> Self {
        Self { get }
    }

    fn option(&self, key: &str) -> Option<String> {
        (self.get)(&format!("CLAUDE_PLUGIN_OPTION_{}", key.to_uppercase()))
            .filter(|value| !value.is_empty())
    }

    pub fn on(&self, key: &str) -> bool {
        let default = matches!(key, "enabled" | "publish_on_end");
        self.option(key).map_or(default, |value| value == "true")
    }

    fn path(&self, root: &Path, key: &str, default: &str) -> PathBuf {
        // `join` keeps an absolute path as it is.
        root.join(self.option(key).as_deref().unwrap_or(default))
    }

    pub fn log(&self, root: &Path) -> PathBuf {
        self.path(root, "log_path", ".skogai/logs/event.jsonl")
    }

    pub fn journal(&self, root: &Path) -> PathBuf {
        self.path(root, "journal_path", ".skogai/logs/journal.md")
    }

    pub fn state_dir(&self, root: &Path) -> PathBuf {
        self.path(root, "state_dir", ".skogai/tmp")
    }

    /// Whether the `events` option lets `event` into the log.
    pub fn logs(&self, event: &str) -> bool {
        self.option("events").is_none_or(|patterns| {
            patterns
                .split_whitespace()
                .any(|pattern| glob(pattern.as_bytes(), event.as_bytes()))
        })
    }
}

/// `*` and `?`; everything else is literal. Event names need no more.
fn glob(pattern: &[u8], text: &[u8]) -> bool {
    match (pattern.split_first(), text.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => {
            glob(rest, text)
                || text
                    .split_first()
                    .is_some_and(|(_, tail)| glob(pattern, tail))
        }
        (Some((b'?', rest)), Some((_, tail))) => glob(rest, tail),
        (Some((p, rest)), Some((t, tail))) => p == t && glob(rest, tail),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn event_filter() {
        let logs = |events: &str, event: &str| {
            let events = events.to_string();
            Settings::new(move |key: &str| {
                (key == "CLAUDE_PLUGIN_OPTION_EVENTS").then(|| events.clone())
            })
            .logs(event)
        };
        assert!(logs("", "Stop"));
        assert!(logs("*", "Stop"));
        assert!(logs("Pre* Stop", "Stop"));
        assert!(logs("*ToolUse", "PostToolUse"));
        assert!(!logs("*ToolUse", "PostToolUseFailure"));
        assert!(!logs("Stop", "SubagentStop"));
        assert!(logs("Sto?", "Stop"));
        assert!(!logs("Stop?", "Stop"));
    }

    /// plugin.json's defaults never reach a hook, so the ones here have to be the same.
    #[test]
    fn defaults_match_the_manifest() {
        let manifest: Value = serde_json::from_str(include_str!(
            "../../../plugins/skogai-events/.claude-plugin/plugin.json"
        ))
        .unwrap();
        let settings = Settings::new(|_: &str| None);
        let root = Path::new("/r");
        for (key, option) in manifest["userConfig"].as_object().unwrap() {
            let default = &option["default"];
            match key.as_str() {
                "events" => assert_eq!(default, "*"),
                "log_path" => {
                    assert_eq!(settings.log(root), root.join(default.as_str().unwrap()));
                }
                "journal_path" => {
                    assert_eq!(settings.journal(root), root.join(default.as_str().unwrap()));
                }
                "state_dir" => {
                    assert_eq!(
                        settings.state_dir(root),
                        root.join(default.as_str().unwrap())
                    );
                }
                // Read by hooks/register.ts, which does get the manifest's defaults.
                "status_line" => {}
                _ => assert_eq!(settings.on(key), default.as_bool().unwrap(), "{key}"),
            }
        }
    }
}
