//! fnox checks for `skogai doctor`: the age key is in place and private, and
//! `fnox check` (run through `mise exec`, so the hub's fnox) resolves every required
//! secret. `mise secrets ls` only lists names, so it cannot prove decryption.
//! Never reads or prints a value.

use std::fs;
use std::path::Path;

use super::{CheckItem, CheckStatus};

/// Age key path relative to `$HOME`.
pub const AGE_KEY_REL: &str = ".config/fnox/age.txt";

fn item(name: &str, required: bool, status: CheckStatus, detail: impl Into<String>) -> CheckItem {
    CheckItem {
        name: name.to_string(),
        category: "fnox",
        required,
        status,
        detail: detail.into(),
    }
}

/// The fnox checks, or nothing when the hub has no `fnox.toml`.
///
/// `mise_bin` is `Some` only when mise is on PATH and loads the hub config, since
/// fnox is one of the hub's `[tools]`.
#[must_use]
pub fn checks(
    hub_dir: Option<&Path>,
    home: Option<&Path>,
    mise_bin: Option<&Path>,
) -> Vec<CheckItem> {
    let Some(hub) = hub_dir.filter(|h| h.join("fnox.toml").is_file()) else {
        return Vec::new();
    };
    let key = home.map(|h| h.join(AGE_KEY_REL));
    let key_check = check_age_key(key.as_deref());
    let key_ok = key_check.status != CheckStatus::Fail;
    let secrets = match mise_bin {
        None => item(
            "fnox_secrets",
            false,
            CheckStatus::Warn,
            "skipped: mise is missing or does not load the hub config",
        ),
        Some(_) if !key_ok => item(
            "fnox_secrets",
            false,
            CheckStatus::Warn,
            "skipped: no usable age key",
        ),
        Some(mise) => match super::run_silent(mise, &["exec", "--", "fnox", "check"], hub) {
            Ok(()) => item(
                "fnox_secrets",
                true,
                CheckStatus::Ok,
                "`fnox check` resolves every required secret",
            ),
            Err(status) => item(
                "fnox_secrets",
                true,
                CheckStatus::Fail,
                format!(
                    "`fnox check` failed ({status}); run `mise exec -- fnox check` in {} to see why",
                    hub.display()
                ),
            ),
        },
    };
    vec![key_check, secrets]
}

fn check_age_key(key: Option<&Path>) -> CheckItem {
    const NAME: &str = "fnox_age_key";
    let Some(key) = key else {
        return item(
            NAME,
            true,
            CheckStatus::Fail,
            "HOME is unset; cannot find the age key",
        );
    };
    let fix = "copy it from a machine that has it (see .skogai/docs/setup.md step 7)";
    let meta = match fs::metadata(key) {
        Ok(meta) if meta.is_file() => meta,
        Ok(_) => {
            return item(
                NAME,
                true,
                CheckStatus::Fail,
                format!("{} is not a regular file", key.display()),
            );
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return item(
                NAME,
                true,
                CheckStatus::Fail,
                format!("{} not found; {fix}", key.display()),
            );
        }
        Err(err) => {
            return item(
                NAME,
                true,
                CheckStatus::Fail,
                format!("{}: {err}", key.display()),
            );
        }
    };
    if let Some(mode) = loose_mode(&meta) {
        return item(
            NAME,
            true,
            CheckStatus::Fail,
            format!(
                "{} has mode {mode:o}, readable by others; run `chmod 600 {}`",
                key.display(),
                key.display()
            ),
        );
    }
    item(
        NAME,
        true,
        CheckStatus::Ok,
        format!("{} (private)", key.display()),
    )
}

/// Whether the key is a file that group or others have access to.
pub(super) fn is_loose(key: &Path) -> bool {
    fs::metadata(key).is_ok_and(|meta| meta.is_file() && loose_mode(&meta).is_some())
}

/// The permission bits, when group or others have any access.
#[cfg(unix)]
fn loose_mode(meta: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    let mode = meta.permissions().mode() & 0o777;
    (mode & 0o077 != 0).then_some(mode)
}

#[cfg(not(unix))]
fn loose_mode(_meta: &fs::Metadata) -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_fnox_toml_means_no_checks() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(checks(None, None, None).is_empty());
        assert!(checks(Some(tmp.path()), Some(tmp.path()), None).is_empty());
    }

    #[test]
    fn age_key_presence_and_mode() {
        let tmp = tempfile::tempdir().unwrap();
        let hub = tmp.path().join("hub");
        let home = tmp.path().join("home");
        fs::create_dir_all(&hub).unwrap();
        fs::write(hub.join("fnox.toml"), "").unwrap();

        let c = checks(Some(&hub), Some(&home), None);
        assert_eq!(c[0].name, "fnox_age_key");
        assert_eq!(c[0].status, CheckStatus::Fail);
        assert_eq!(c[1].name, "fnox_secrets");
        assert_eq!(c[1].status, CheckStatus::Warn);

        let key = home.join(AGE_KEY_REL);
        fs::create_dir_all(key.parent().unwrap()).unwrap();
        fs::write(&key, "AGE-SECRET-KEY-1TEST\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&key, fs::Permissions::from_mode(0o644)).unwrap();
            let loose = check_age_key(Some(&key));
            assert_eq!(loose.status, CheckStatus::Fail);
            assert!(loose.detail.contains("644"), "{}", loose.detail);
            assert!(!loose.detail.contains("AGE-SECRET"), "{}", loose.detail);
            fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert_eq!(check_age_key(Some(&key)).status, CheckStatus::Ok);
    }
}
