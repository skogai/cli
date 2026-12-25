//! `skogai doctor --fix`: make the simple, safe repairs doctor's checks ask for.
//!
//! Every fix is idempotent and only touches what its check reported. Whatever needs a person
//! (a missing key, a re-login) comes back as `manual` with the check's own advice.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use schemars::JsonSchema;
use serde::Serialize;

use super::{CheckItem, CheckStatus, MiseEnv, fnox, mise, submodules};
use crate::error::SkogaiError;
use crate::fs::atomic_write;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FixStatus {
    /// The repair was made.
    Fixed,
    /// `--dry-run`: the repair that would be made.
    Planned,
    /// Needs a person; the detail says what to do.
    Manual,
    /// The repair was tried and did not work.
    Failed,
}

impl FixStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Planned => "planned",
            Self::Manual => "manual",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct FixItem {
    /// The check this belongs to.
    pub check: String,
    pub status: FixStatus,
    pub detail: String,
}

/// A repair doctor can make by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Fix {
    /// Set the variable that makes mise read the hub config, for the next login.
    MiseConfigEnv(PathBuf),
    /// `mise install` in the hub.
    MiseTools(PathBuf),
    /// `git submodule update --init` for submodules that are not checked out. Checked-out ones
    /// are left alone, so local work in them never moves.
    Submodules(PathBuf, Vec<String>),
    /// `chmod 600` on the age key.
    KeyMode(PathBuf),
}

impl Fix {
    fn label(&self) -> String {
        match self {
            Self::MiseConfigEnv(file) => format!(
                "set {}={} in {}; log out and back in, then run `skogai doctor --fix` again to fix what depends on it",
                mise::ENV_KEY,
                mise::HUB_CONFIG_REL,
                file.display()
            ),
            Self::MiseTools(hub) => format!("mise -C {} install", hub.display()),
            Self::Submodules(hub, paths) => format!(
                "git -C {} submodule update --init -- {}",
                hub.display(),
                paths.join(" ")
            ),
            Self::KeyMode(key) => format!("chmod 600 {}", key.display()),
        }
    }

    fn apply(&self, tools: &Tools) -> Result<(), String> {
        match self {
            Self::MiseConfigEnv(file) => write_env(file).map_err(|e| e.to_string()),
            Self::MiseTools(hub) => run_step(tools.mise, &["install"], hub),
            Self::Submodules(hub, paths) => {
                let mut args = vec!["submodule", "update", "--init", "--"];
                args.extend(paths.iter().map(String::as_str));
                run_step(tools.git, &args, hub)
            }
            Self::KeyMode(key) => make_private(key).map_err(|e| format!("{}: {e}", key.display())),
        }
    }
}

/// The programs fixes run, when they are on `PATH`.
#[derive(Debug, Default, Clone, Copy)]
pub struct Tools<'a> {
    pub git: Option<&'a Path>,
    pub mise: Option<&'a Path>,
}

/// One entry per check that is not ok, in check order. A check that was only skipped is left
/// out: its cause has an entry of its own.
#[must_use]
pub fn fix_all(
    checks: &[CheckItem],
    hub: Option<&Path>,
    env: &MiseEnv,
    tools: &Tools,
    dry_run: bool,
) -> Vec<FixItem> {
    checks
        .iter()
        .filter(|c| c.status != CheckStatus::Ok && !c.detail.starts_with("skipped:"))
        .map(|check| {
            let (status, detail) = match plan(check, hub, env, tools) {
                None => (FixStatus::Manual, check.detail.clone()),
                Some(fix) if dry_run => (FixStatus::Planned, fix.label()),
                Some(fix) => match fix.apply(tools) {
                    Ok(()) => (FixStatus::Fixed, fix.label()),
                    Err(err) => (FixStatus::Failed, format!("{}: {err}", fix.label())),
                },
            };
            FixItem {
                check: check.name.clone(),
                status,
                detail,
            }
        })
        .collect()
}

fn plan(check: &CheckItem, hub: Option<&Path>, env: &MiseEnv, tools: &Tools) -> Option<Fix> {
    match check.name.as_str() {
        "mise_config_env" => {
            let dir = env.environment_d.as_deref()?;
            let ours = dir.join(mise::ENV_FILE);
            match mise::environment_d_value(dir) {
                // Already right, so only a new login is missing.
                Some((_, value)) if value == mise::HUB_CONFIG_REL => None,
                // Another file sets something else and may win over ours.
                Some((file, _)) if file != ours => None,
                _ => Some(Fix::MiseConfigEnv(ours)),
            }
        }
        "mise_tools" => {
            tools.mise?;
            Some(Fix::MiseTools(hub?.to_path_buf()))
        }
        "submodules" => {
            let hub = hub?;
            let missing = submodules::uninitialised(hub, tools.git?);
            (!missing.is_empty()).then(|| Fix::Submodules(hub.to_path_buf(), missing))
        }
        "fnox_age_key" => {
            let key = env.home.as_deref()?.join(fnox::AGE_KEY_REL);
            fnox::is_loose(&key).then_some(Fix::KeyMode(key))
        }
        _ => None,
    }
}

/// Set the variable in `file`, keeping its other lines.
fn write_env(file: &Path) -> Result<(), SkogaiError> {
    // Write through a symlink, so a file managed as a dotfile stays linked.
    let target = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let old = match fs::read_to_string(&target) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(SkogaiError::io(&target, err)),
    };
    let prefix = format!("{}=", mise::ENV_KEY);
    let mut text = String::new();
    for line in old.lines().filter(|l| !l.trim_start().starts_with(&prefix)) {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(&format!("{prefix}{}\n", mise::HUB_CONFIG_REL));
    atomic_write(&target, text.as_bytes()).map(|_| ())
}

#[cfg(unix)]
fn make_private(key: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(key, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn make_private(_key: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Run a program in `cwd` with its stdout on our stderr: stdout is the report's.
fn run_step(bin: Option<&Path>, args: &[&str], cwd: &Path) -> Result<(), String> {
    let bin = bin.ok_or("not found on PATH")?;
    let status = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(std::io::stderr())
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(status.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failing(name: &str) -> CheckItem {
        CheckItem {
            name: name.to_string(),
            category: "test",
            required: true,
            status: CheckStatus::Fail,
            detail: "do it yourself".to_string(),
        }
    }

    #[test]
    fn unknown_checks_are_manual_and_ok_or_skipped_ones_are_left_out() {
        let mut ok = failing("git");
        ok.status = CheckStatus::Ok;
        let mut skipped = failing("mise_tools");
        skipped.detail = "skipped: mise not on PATH".to_string();
        let checks = [ok, skipped, failing("mise_activated")];
        let fixes = fix_all(&checks, None, &MiseEnv::default(), &Tools::default(), false);
        assert_eq!(fixes.len(), 1);
        assert_eq!(fixes[0].check, "mise_activated");
        assert_eq!(fixes[0].status, FixStatus::Manual);
        assert_eq!(fixes[0].detail, "do it yourself");
    }

    #[test]
    fn config_env_is_planned_written_once_and_never_fights_another_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("environment.d");
        let env = MiseEnv {
            environment_d: Some(dir.clone()),
            ..MiseEnv::default()
        };
        let run = |dry| {
            let checks = [failing("mise_config_env")];
            fix_all(&checks, None, &env, &Tools::default(), dry)[0].status
        };
        let ours = dir.join(mise::ENV_FILE);
        let label = Fix::MiseConfigEnv(ours.clone()).label();
        assert!(label.contains("run `skogai doctor --fix` again"), "{label}");

        assert_eq!(run(true), FixStatus::Planned);
        assert!(!dir.exists(), "a dry run writes nothing");

        fs::create_dir_all(&dir).unwrap();
        fs::write(&ours, "# mine\nMISE_DEFAULT_CONFIG_FILENAME=old\nA=1").unwrap();
        assert_eq!(run(false), FixStatus::Fixed);
        assert_eq!(
            fs::read_to_string(&ours).unwrap(),
            "# mine\nA=1\nMISE_DEFAULT_CONFIG_FILENAME=.skogai/config/mise.toml\n"
        );
        assert_eq!(run(false), FixStatus::Manual, "only a login is missing now");

        let other = dir.join("90-other.conf");
        fs::write(&other, "MISE_DEFAULT_CONFIG_FILENAME=x\n").unwrap();
        assert_eq!(run(false), FixStatus::Manual);
        assert_eq!(
            fs::read_to_string(&other).unwrap(),
            "MISE_DEFAULT_CONFIG_FILENAME=x\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn config_env_writes_through_a_symlink() {
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("dotfile");
        let link = tmp.path().join("link.conf");
        fs::write(&real, "A=1\n").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_env(&link).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert!(fs::read_to_string(&real).unwrap().contains(mise::ENV_KEY));
    }
}
