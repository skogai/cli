//! mise checks for `skogai doctor`: that mise reads the hub config, meets the hub's
//! `min_version`, and has every hub `[tools]` entry installed.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{CheckItem, CheckStatus};

/// Hub config path relative to the hub root; also the value `MISE_DEFAULT_CONFIG_FILENAME` must hold.
pub const HUB_CONFIG_REL: &str = crate::context::HUB_MARKER;
const ENV_KEY: &str = "MISE_DEFAULT_CONFIG_FILENAME";
const CATEGORY: &str = "mise";

/// Environment the mise, fnox and shell checks read, captured once so tests can supply their own.
#[derive(Debug, Default, Clone)]
pub struct MiseEnv {
    /// `MISE_DEFAULT_CONFIG_FILENAME` as seen by this process.
    pub default_config_filename: Option<OsString>,
    /// systemd `environment.d` directory to look for the variable in (Linux only).
    pub environment_d: Option<PathBuf>,
    /// `$HOME` (or `%USERPROFILE%`), where the fnox age key lives (`~/.config/fnox/age.txt`).
    pub home: Option<PathBuf>,
    /// `MISE_SHELL`, exported by `mise activate`.
    pub mise_shell: Option<OsString>,
    /// `__MISE_SESSION` or `__MISE_DIFF` is set: `mise hook-env` ran in this shell.
    pub hook_env_ran: bool,
    /// Running under Claude Code (`CLAUDECODE` is set).
    pub claude_code: bool,
    /// `$CLAUDE_CONFIG_DIR`, else `~/.claude`.
    pub claude_config_dir: Option<PathBuf>,
    /// Login shell from `$SHELL`.
    pub login_shell: Option<OsString>,
}

impl MiseEnv {
    #[must_use]
    pub fn from_process() -> Self {
        let get = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
        let environment_d = if cfg!(target_os = "linux") {
            get("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| get("HOME").map(|h| PathBuf::from(h).join(".config")))
                .map(|c| c.join("environment.d"))
        } else {
            None
        };
        Self {
            default_config_filename: get(ENV_KEY),
            environment_d,
            home: get("HOME")
                .or_else(|| get("USERPROFILE"))
                .map(PathBuf::from),
            mise_shell: get("MISE_SHELL"),
            hook_env_ran: get("__MISE_SESSION").is_some() || get("__MISE_DIFF").is_some(),
            claude_code: get("CLAUDECODE").is_some(),
            claude_config_dir: get("CLAUDE_CONFIG_DIR")
                .map(PathBuf::from)
                .or_else(|| get("HOME").map(|h| PathBuf::from(h).join(".claude"))),
            login_shell: get("SHELL"),
        }
    }
}

/// Hub `min_version`: a plain string is a hard minimum; mise also accepts `{ hard, soft }`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MinVersion {
    pub hard: Option<String>,
    pub soft: Option<String>,
}

#[derive(Debug, Default)]
struct HubConfig {
    min_version: MinVersion,
    tools: Vec<String>,
}

fn item(name: &str, required: bool, status: CheckStatus, detail: impl Into<String>) -> CheckItem {
    CheckItem {
        name: name.to_string(),
        category: CATEGORY,
        required,
        status,
        detail: detail.into(),
    }
}

/// All mise checks. Empty when there is no hub; one warning when the hub has no mise config.
#[must_use]
pub fn checks(hub_dir: Option<&Path>, mise_bin: Option<&Path>, env: &MiseEnv) -> Vec<CheckItem> {
    let Some(hub) = hub_dir.filter(|h| h.is_dir()) else {
        return Vec::new();
    };
    let hub_config = hub.join(HUB_CONFIG_REL);
    if !hub_config.is_file() {
        return vec![item(
            "mise_hub_config",
            false,
            CheckStatus::Warn,
            format!("{} not found; mise checks skipped", hub_config.display()),
        )];
    }
    let config = match fs::read_to_string(&hub_config)
        .map_err(|e| e.to_string())
        .and_then(|text| parse_hub_config(&text))
    {
        Ok(config) => config,
        Err(err) => {
            return vec![item(
                "mise_hub_config",
                true,
                CheckStatus::Fail,
                format!("{}: {err}", hub_config.display()),
            )];
        }
    };

    let mut out = vec![check_env(env)];
    let Some(mise) = mise_bin else {
        for name in ["mise_config_loaded", "mise_version", "mise_tools"] {
            out.push(item(
                name,
                false,
                CheckStatus::Warn,
                "skipped: mise not on PATH",
            ));
        }
        return out;
    };

    let loaded = match run_mise(mise, &["config", "ls", "--json"], hub) {
        Ok(stdout) => evaluate_config_ls(&stdout, &hub_config),
        Err(err) => item(
            "mise_config_loaded",
            true,
            CheckStatus::Fail,
            format!("`mise config ls` failed: {err}"),
        ),
    };
    let hub_loaded = loaded.status == CheckStatus::Ok;
    out.push(loaded);

    out.push(match run_mise(mise, &["--version"], hub) {
        Ok(stdout) => evaluate_version(&stdout, &config.min_version),
        Err(err) => item(
            "mise_version",
            true,
            CheckStatus::Fail,
            format!("`mise --version` failed: {err}"),
        ),
    });

    out.push(if !hub_loaded {
        item(
            "mise_tools",
            false,
            CheckStatus::Warn,
            "skipped: mise does not load the hub config",
        )
    } else {
        match run_mise(mise, &["ls", "--current", "--json"], hub) {
            Ok(stdout) => evaluate_tools(&stdout, &config.tools),
            Err(err) => item(
                "mise_tools",
                true,
                CheckStatus::Fail,
                format!("`mise ls --current` failed: {err}"),
            ),
        }
    });
    out
}

fn parse_hub_config(text: &str) -> Result<HubConfig, String> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let min_version = match table.get("min_version") {
        None => MinVersion::default(),
        Some(toml::Value::String(s)) => MinVersion {
            hard: Some(s.clone()),
            soft: None,
        },
        Some(toml::Value::Table(t)) => {
            let field = |k: &str| t.get(k).and_then(toml::Value::as_str).map(str::to_string);
            MinVersion {
                hard: field("hard"),
                soft: field("soft"),
            }
        }
        Some(other) => {
            return Err(format!(
                "min_version has unexpected type {}",
                other.type_str()
            ));
        }
    };
    let tools = table
        .get("tools")
        .and_then(toml::Value::as_table)
        .map(|t| t.keys().cloned().collect())
        .unwrap_or_default();
    Ok(HubConfig { min_version, tools })
}

fn run_mise(mise: &Path, args: &[&str], cwd: &Path) -> Result<String, String> {
    super::run_capture(mise, args, cwd)
}

fn check_env(env: &MiseEnv) -> CheckItem {
    const NAME: &str = "mise_config_env";
    let fix = format!(
        "put {ENV_KEY}={HUB_CONFIG_REL} in ~/.config/environment.d/50-skogai-mise.conf and log in again"
    );
    match env.default_config_filename.as_deref() {
        None => item(
            NAME,
            true,
            CheckStatus::Fail,
            format!("{ENV_KEY} is unset; {fix}"),
        ),
        Some(v) if v != HUB_CONFIG_REL => item(
            NAME,
            true,
            CheckStatus::Fail,
            format!(
                "{ENV_KEY}={}, expected {HUB_CONFIG_REL}; {fix}",
                v.to_string_lossy()
            ),
        ),
        Some(_) => match env.environment_d.as_deref() {
            Some(dir) if !environment_d_sets(dir) => item(
                NAME,
                true,
                CheckStatus::Warn,
                format!(
                    "{ENV_KEY} is set here but not in {}/*.conf; the root mise.toml [env] only reaches child processes, so a fresh login shell may not have it",
                    dir.display()
                ),
            ),
            _ => item(
                NAME,
                true,
                CheckStatus::Ok,
                format!("{ENV_KEY}={HUB_CONFIG_REL}"),
            ),
        },
    }
}

/// Whether any `*.conf` in a systemd `environment.d` dir assigns the variable.
fn environment_d_sets(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "conf"))
        .filter_map(|p| fs::read_to_string(p).ok())
        .any(|text| {
            text.lines()
                .map(str::trim_start)
                .any(|l| l.starts_with(&format!("{ENV_KEY}=")))
        })
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

#[derive(Deserialize)]
struct ConfigLsEntry {
    path: PathBuf,
}

fn evaluate_config_ls(stdout: &str, hub_config: &Path) -> CheckItem {
    const NAME: &str = "mise_config_loaded";
    let entries: Vec<ConfigLsEntry> = match serde_json::from_str(stdout) {
        Ok(entries) => entries,
        Err(err) => {
            return item(
                NAME,
                true,
                CheckStatus::Fail,
                format!("cannot parse `mise config ls --json`: {err}"),
            );
        }
    };
    if entries.iter().any(|e| same_path(&e.path, hub_config)) {
        item(
            NAME,
            true,
            CheckStatus::Ok,
            format!("{} (listed by `mise config ls`)", hub_config.display()),
        )
    } else {
        item(
            NAME,
            true,
            CheckStatus::Fail,
            format!(
                "`mise config ls` does not list {}; mise ignores the hub's tools, tasks and secrets",
                hub_config.display()
            ),
        )
    }
}

/// Numeric dot segments of a version, e.g. `2026.10.4-DEBUG` -> `[2026, 10, 4]`.
fn version_parts(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches('v');
    let mut parts = Vec::new();
    for seg in v.split('.') {
        let digits: String = seg.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            break;
        }
        parts.push(digits.parse().ok()?);
        if digits.len() != seg.len() {
            break;
        }
    }
    (!parts.is_empty()).then_some(parts)
}

fn compare_versions(a: &[u64], b: &[u64]) -> Ordering {
    let len = a.len().max(b.len());
    let at = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    (0..len)
        .map(|i| at(a, i).cmp(&at(b, i)))
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
}

/// The version from `mise --version`, e.g. `2026.10.4 linux-x64 (2026-10-20)`.
fn parse_mise_version(stdout: &str) -> Option<(String, Vec<u64>)> {
    stdout
        .split_whitespace()
        .find_map(|tok| version_parts(tok).map(|p| (tok.to_string(), p)))
}

fn evaluate_version(stdout: &str, min: &MinVersion) -> CheckItem {
    const NAME: &str = "mise_version";
    let Some((current, parts)) = parse_mise_version(stdout) else {
        return item(
            NAME,
            true,
            CheckStatus::Fail,
            format!(
                "cannot read a version from `mise --version`: {}",
                stdout.trim()
            ),
        );
    };
    let below = |want: &Option<String>| {
        want.as_deref().and_then(|w| {
            version_parts(w)
                .filter(|wp| compare_versions(&parts, wp).is_lt())
                .map(|_| w.to_string())
        })
    };
    if let Some(hard) = below(&min.hard) {
        item(
            NAME,
            true,
            CheckStatus::Fail,
            format!("{current} is older than the hub min_version {hard}; run `mise self-update`"),
        )
    } else if let Some(soft) = below(&min.soft) {
        item(
            NAME,
            true,
            CheckStatus::Warn,
            format!("{current} is older than the hub's recommended {soft}; run `mise self-update`"),
        )
    } else {
        let floor = min.hard.as_deref().or(min.soft.as_deref());
        let detail = floor.map_or_else(
            || format!("{current} (hub sets no min_version)"),
            |m| format!("{current} (>= {m})"),
        );
        item(NAME, true, CheckStatus::Ok, detail)
    }
}

#[derive(Deserialize)]
struct LsEntry {
    #[serde(default)]
    version: String,
    #[serde(default)]
    installed: bool,
}

fn evaluate_tools(stdout: &str, hub_tools: &[String]) -> CheckItem {
    const NAME: &str = "mise_tools";
    let listed: BTreeMap<String, Vec<LsEntry>> = match serde_json::from_str(stdout) {
        Ok(listed) => listed,
        Err(err) => {
            return item(
                NAME,
                true,
                CheckStatus::Fail,
                format!("cannot parse `mise ls --current --json`: {err}"),
            );
        }
    };
    let mut missing = Vec::new();
    let mut unreported = Vec::new();
    for tool in hub_tools {
        match listed.get(tool) {
            None => unreported.push(tool.clone()),
            Some(entries) => missing.extend(
                entries
                    .iter()
                    .filter(|e| !e.installed)
                    .map(|e| format!("{tool}@{}", e.version)),
            ),
        }
    }
    if !missing.is_empty() {
        item(
            NAME,
            true,
            CheckStatus::Fail,
            format!("not installed: {}; run `mise install`", missing.join(", ")),
        )
    } else if !unreported.is_empty() {
        item(
            NAME,
            false,
            CheckStatus::Warn,
            format!(
                "not reported by `mise ls --current`: {}",
                unreported.join(", ")
            ),
        )
    } else {
        item(
            NAME,
            true,
            CheckStatus::Ok,
            format!("{} hub tools installed", hub_tools.len()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn min(hard: Option<&str>, soft: Option<&str>) -> MinVersion {
        MinVersion {
            hard: hard.map(str::to_string),
            soft: soft.map(str::to_string),
        }
    }

    #[test]
    fn parses_hub_config_min_version_and_tools() {
        let c = parse_hub_config(
            "min_version = \"2026.10.4\"\n[tools]\n\"packslip:github.com/skogai/cli\" = \"latest\"\nfnox = \"latest\"\n",
        )
        .unwrap();
        assert_eq!(c.min_version, min(Some("2026.10.4"), None));
        assert_eq!(c.tools, ["fnox", "packslip:github.com/skogai/cli"]);

        let t = parse_hub_config("min_version = { hard = \"2026.1.0\", soft = \"2026.10.4\" }")
            .unwrap();
        assert_eq!(t.min_version, min(Some("2026.1.0"), Some("2026.10.4")));
        assert!(t.tools.is_empty());

        assert!(parse_hub_config("min_version = 3").is_err());
        assert!(parse_hub_config("not toml =").is_err());
    }

    #[test]
    fn version_parsing_and_ordering() {
        assert_eq!(version_parts("2026.10.4"), Some(vec![2026, 10, 4]));
        assert_eq!(version_parts("v2026.9.0-DEBUG"), Some(vec![2026, 9, 0]));
        assert_eq!(version_parts("linux-x64"), None);
        assert_eq!(
            parse_mise_version("2026.10.4 linux-x64 (2026-10-20)")
                .unwrap()
                .1,
            vec![2026, 10, 4]
        );
        assert_eq!(
            parse_mise_version("mise 2026.11.1 macos-arm64").unwrap().0,
            "2026.11.1"
        );
        assert!(compare_versions(&[2026, 9, 9], &[2026, 10, 4]).is_lt());
        assert!(compare_versions(&[2026, 10], &[2026, 10, 0]).is_eq());
        assert!(compare_versions(&[2027, 1, 0], &[2026, 12, 9]).is_gt());
    }

    #[test]
    fn version_check_statuses() {
        let out = "2026.10.4 linux-x64 (2026-10-20)";
        let ok = evaluate_version(out, &min(Some("2026.10.4"), None));
        assert_eq!(ok.status, CheckStatus::Ok);
        let old = evaluate_version("2026.9.0 linux-x64", &min(Some("2026.10.4"), None));
        assert_eq!(old.status, CheckStatus::Fail);
        assert!(old.detail.contains("2026.10.4"), "{}", old.detail);
        let soft = evaluate_version("2026.9.0", &min(Some("2026.1.0"), Some("2026.10.4")));
        assert_eq!(soft.status, CheckStatus::Warn);
        let none = evaluate_version(out, &MinVersion::default());
        assert_eq!(none.status, CheckStatus::Ok);
        let junk = evaluate_version("garbage", &MinVersion::default());
        assert_eq!(junk.status, CheckStatus::Fail);
    }

    #[test]
    fn config_ls_must_list_hub_config() {
        let tmp = tempfile::tempdir().unwrap();
        let hub_config = tmp.path().join("mise.toml");
        fs::write(&hub_config, "").unwrap();
        let listed = format!(
            r#"[{{"path":"/etc/mise/config.toml","tools":[]}},{{"path":{},"tools":["fnox"]}}]"#,
            serde_json::to_string(&hub_config).unwrap()
        );
        assert_eq!(
            evaluate_config_ls(&listed, &hub_config).status,
            CheckStatus::Ok
        );
        let other = r#"[{"path":"/home/u/.config/mise/config.toml","tools":[]}]"#;
        assert_eq!(
            evaluate_config_ls(other, &hub_config).status,
            CheckStatus::Fail
        );
        assert_eq!(
            evaluate_config_ls("not json", &hub_config).status,
            CheckStatus::Fail
        );
    }

    #[test]
    fn tools_check_reports_missing_and_unreported() {
        let tools = vec!["fnox".to_string(), "jq".to_string()];
        let all = r#"{"fnox":[{"version":"1.2.0","installed":true}],"jq":[{"version":"1.7","installed":true}]}"#;
        assert_eq!(evaluate_tools(all, &tools).status, CheckStatus::Ok);

        let missing = r#"{"fnox":[{"version":"1.2.0","installed":false}],"jq":[{"version":"1.7","installed":true}]}"#;
        let m = evaluate_tools(missing, &tools);
        assert_eq!(m.status, CheckStatus::Fail);
        assert!(m.detail.contains("fnox@1.2.0"), "{}", m.detail);

        let partial = r#"{"fnox":[{"version":"1.2.0","installed":true}]}"#;
        let p = evaluate_tools(partial, &tools);
        assert_eq!(p.status, CheckStatus::Warn);
        assert!(p.detail.contains("jq"), "{}", p.detail);
    }

    #[test]
    fn env_check() {
        let tmp = tempfile::tempdir().unwrap();
        let envd = tmp.path().join("environment.d");
        let mut env = MiseEnv::default();
        assert_eq!(check_env(&env).status, CheckStatus::Fail);

        env.default_config_filename = Some("mise.toml".into());
        assert_eq!(check_env(&env).status, CheckStatus::Fail);

        env.default_config_filename = Some(HUB_CONFIG_REL.into());
        assert_eq!(check_env(&env).status, CheckStatus::Ok);

        env.environment_d = Some(envd.clone());
        assert_eq!(check_env(&env).status, CheckStatus::Warn);

        fs::create_dir_all(&envd).unwrap();
        fs::write(
            envd.join("50-skogai-mise.conf"),
            format!("{ENV_KEY}={HUB_CONFIG_REL}\n"),
        )
        .unwrap();
        assert_eq!(check_env(&env).status, CheckStatus::Ok);
    }

    #[test]
    fn no_hub_means_no_checks_and_missing_config_warns() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(checks(None, None, &MiseEnv::default()).is_empty());
        let c = checks(Some(tmp.path()), None, &MiseEnv::default());
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].name, "mise_hub_config");
        assert_eq!(c[0].status, CheckStatus::Warn);
    }
}
