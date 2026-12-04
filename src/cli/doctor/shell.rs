//! Shell checks for `skogai doctor`: mise is active in this shell (or `mise hook-env`
//! ran, as the hub's Claude Code `SessionStart` hook does), and mise can print the
//! `skogai` completions shipped through the `packslip:` backend.

use std::ffi::OsStr;
use std::path::Path;

use super::{CheckItem, CheckStatus, MiseEnv};

const SHELLS: [&str; 3] = ["zsh", "bash", "fish"];

fn item(name: &str, required: bool, status: CheckStatus, detail: impl Into<String>) -> CheckItem {
    CheckItem {
        name: name.to_string(),
        category: "shell",
        required,
        status,
        detail: detail.into(),
    }
}

/// The shell checks. `mise_bin` is `Some` only when mise is on PATH and loads the hub config.
#[must_use]
pub fn checks(hub: &Path, mise_bin: Option<&Path>, env: &MiseEnv) -> Vec<CheckItem> {
    let shell = completion_shell(env);
    let completions = match mise_bin {
        None => item(
            "skogai_completions",
            false,
            CheckStatus::Warn,
            "skipped: mise is missing or does not load the hub config",
        ),
        Some(mise) => evaluate_completion(
            shell,
            super::run_capture(mise, &["completion", shell, "--tool", "skogai"], hub),
        ),
    };
    vec![check_activated(env), completions]
}

/// The shell to ask completions for: the active mise shell, else `$SHELL`, else zsh.
fn completion_shell(env: &MiseEnv) -> &'static str {
    [env.mise_shell.as_deref(), env.login_shell.as_deref()]
        .into_iter()
        .flatten()
        .find_map(|s| {
            let base = Path::new(s).file_name().unwrap_or(OsStr::new(""));
            SHELLS.into_iter().find(|known| base == *known)
        })
        .unwrap_or("zsh")
}

fn check_activated(env: &MiseEnv) -> CheckItem {
    const NAME: &str = "mise_activated";
    if let Some(shell) = &env.mise_shell {
        item(
            NAME,
            true,
            CheckStatus::Ok,
            format!("MISE_SHELL={}", shell.to_string_lossy()),
        )
    } else if env.hook_env_ran {
        let via = if env.claude_code {
            " (Claude Code SessionStart hook)"
        } else {
            ""
        };
        item(
            NAME,
            true,
            CheckStatus::Ok,
            format!("`mise hook-env` ran in this shell{via}"),
        )
    } else if env.claude_code {
        item(
            NAME,
            true,
            CheckStatus::Fail,
            "mise is not active; the hub's SessionStart hook in .claude/settings.json runs `mise hook-env`, so start Claude Code inside the hub",
        )
    } else {
        item(
            NAME,
            true,
            CheckStatus::Fail,
            "mise is not active in this shell; add `eval \"$(mise activate zsh)\"` to ~/.zshrc and open a new shell",
        )
    }
}

fn evaluate_completion(shell: &str, result: Result<String, String>) -> CheckItem {
    const NAME: &str = "skogai_completions";
    match result {
        Ok(script) if !script.trim().is_empty() => item(
            NAME,
            true,
            CheckStatus::Ok,
            format!("`mise completion {shell} --tool skogai` prints a script"),
        ),
        Ok(_) => item(
            NAME,
            true,
            CheckStatus::Fail,
            format!("`mise completion {shell} --tool skogai` printed nothing"),
        ),
        Err(err) => item(
            NAME,
            true,
            CheckStatus::Fail,
            format!("`mise completion {shell} --tool skogai` failed: {err}; run `mise install`"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_markers() {
        let mut env = MiseEnv::default();
        assert_eq!(check_activated(&env).status, CheckStatus::Fail);
        env.claude_code = true;
        let cc = check_activated(&env);
        assert_eq!(cc.status, CheckStatus::Fail);
        assert!(cc.detail.contains("SessionStart"), "{}", cc.detail);
        env.hook_env_ran = true;
        assert_eq!(check_activated(&env).status, CheckStatus::Ok);
        env = MiseEnv {
            mise_shell: Some("zsh".into()),
            ..MiseEnv::default()
        };
        assert_eq!(check_activated(&env).status, CheckStatus::Ok);
    }

    #[test]
    fn picks_completion_shell() {
        let mut env = MiseEnv::default();
        assert_eq!(completion_shell(&env), "zsh");
        env.login_shell = Some("/usr/bin/bash".into());
        assert_eq!(completion_shell(&env), "bash");
        env.mise_shell = Some("fish".into());
        assert_eq!(completion_shell(&env), "fish");
        env = MiseEnv {
            login_shell: Some("/bin/tcsh".into()),
            ..MiseEnv::default()
        };
        assert_eq!(completion_shell(&env), "zsh");
    }

    #[test]
    fn completion_statuses() {
        let ok = evaluate_completion("zsh", Ok("#compdef skogai\n".into()));
        assert_eq!(ok.status, CheckStatus::Ok);
        let empty = evaluate_completion("zsh", Ok("\n".into()));
        assert_eq!(empty.status, CheckStatus::Fail);
        let err = evaluate_completion("zsh", Err("unknown tool".into()));
        assert_eq!(err.status, CheckStatus::Fail);
        assert!(err.detail.contains("unknown tool"), "{}", err.detail);
    }

    #[test]
    fn skips_completions_without_mise() {
        let tmp = tempfile::tempdir().unwrap();
        let c = checks(tmp.path(), None, &MiseEnv::default());
        assert_eq!(c.len(), 2);
        assert_eq!(c[1].status, CheckStatus::Warn);
    }
}
