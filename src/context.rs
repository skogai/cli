use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ValueSource {
    Flag,
    Env,
    Default,
}

impl ValueSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Flag => "flag",
            Self::Env => "env",
            Self::Default => "default",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedPath {
    pub path: PathBuf,
    pub source: ValueSource,
    pub exists: bool,
}

impl ResolvedPath {
    #[must_use]
    pub fn new(path: PathBuf, source: ValueSource) -> Self {
        let exists = path.exists();
        Self {
            path,
            source,
            exists,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SkogaiContext {
    pub cwd: PathBuf,
    pub git_root: Option<PathBuf>,
    pub hub_dir: Option<ResolvedPath>,
    pub local_dir: ResolvedPath,
    pub config_dir: ResolvedPath,
    pub state_dir: ResolvedPath,
    pub system_dir: ResolvedPath,
    pub commands_dirs: Vec<ResolvedPath>,
    pub commands_source: ValueSource,
    pub log_file: ResolvedPath,
    pub json_env: Option<String>,
    pub no_color_env: Option<String>,
}

impl SkogaiContext {
    #[must_use]
    pub fn discover() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::discover_with(&cwd, |key| std::env::var_os(key))
    }

    #[must_use]
    pub fn discover_with<F>(cwd: &Path, get_env: F) -> Self
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let non_empty = |key: &str| -> Option<OsString> { get_env(key).filter(|v| !v.is_empty()) };
        let non_empty_str = |key: &str| -> Option<String> {
            non_empty(key).map(|v| v.to_string_lossy().into_owned())
        };

        let git_root = find_git_root(cwd);

        let home_dir = non_empty("HOME")
            .or_else(|| non_empty("USERPROFILE"))
            .map(PathBuf::from);

        let hub_dir = if let Some(val) = non_empty("SKOGAI") {
            Some(ResolvedPath::new(PathBuf::from(val), ValueSource::Env))
        } else {
            find_hub_dir(cwd).map(|p| ResolvedPath::new(p, ValueSource::Default))
        };

        let local_dir = if let Some(val) = non_empty("SKOGAI_LOCAL_DIR") {
            let p = PathBuf::from(val);
            let resolved = if p.is_absolute() {
                p
            } else {
                git_root.as_deref().unwrap_or(cwd).join(p)
            };
            ResolvedPath::new(resolved, ValueSource::Env)
        } else if let Some(ref root) = git_root {
            ResolvedPath::new(root.join(".skogai"), ValueSource::Default)
        } else {
            let cwd_skogai = cwd.join(".skogai");
            if cwd_skogai.exists() {
                ResolvedPath::new(cwd_skogai, ValueSource::Default)
            } else if let Some(ref hub) = hub_dir {
                ResolvedPath::new(hub.path.join(".skogai"), ValueSource::Default)
            } else {
                ResolvedPath::new(cwd_skogai, ValueSource::Default)
            }
        };

        let config_dir = if let Some(val) = non_empty("SKOGAI_CONFIG_DIR") {
            ResolvedPath::new(PathBuf::from(val), ValueSource::Env)
        } else if let Some(xdg) = non_empty("XDG_CONFIG_HOME") {
            ResolvedPath::new(PathBuf::from(xdg).join("skogai"), ValueSource::Default)
        } else if let Some(ref home) = home_dir {
            ResolvedPath::new(home.join(".config").join("skogai"), ValueSource::Default)
        } else {
            ResolvedPath::new(PathBuf::from(".config/skogai"), ValueSource::Default)
        };

        let state_dir = if let Some(val) = non_empty("SKOGAI_STATE_DIR") {
            ResolvedPath::new(PathBuf::from(val), ValueSource::Env)
        } else if let Some(xdg) = non_empty("XDG_STATE_HOME") {
            ResolvedPath::new(PathBuf::from(xdg).join("skogai"), ValueSource::Default)
        } else if let Some(ref home) = home_dir {
            ResolvedPath::new(
                home.join(".local").join("state").join("skogai"),
                ValueSource::Default,
            )
        } else {
            ResolvedPath::new(PathBuf::from(".local/state/skogai"), ValueSource::Default)
        };

        let system_dir = if let Some(val) = non_empty("SKOGAI_SYSTEM_DIR") {
            ResolvedPath::new(PathBuf::from(val), ValueSource::Env)
        } else {
            ResolvedPath::new(PathBuf::from("/etc/skogai"), ValueSource::Default)
        };

        let mut commands_dirs = Vec::new();
        let mut seen = HashSet::new();
        let mut commands_source = ValueSource::Default;

        if let Some(raw_cmds) = non_empty("SKOGAI_COMMANDS") {
            for dir in std::env::split_paths(&raw_cmds) {
                if dir.as_os_str().is_empty() {
                    continue;
                }
                commands_source = ValueSource::Env;
                if seen.insert(dir.clone()) {
                    commands_dirs.push(ResolvedPath::new(dir, ValueSource::Env));
                }
            }
        }

        for default_dir in [
            local_dir.path.join("commands"),
            config_dir.path.join("commands"),
            system_dir.path.join("commands"),
        ] {
            if seen.insert(default_dir.clone()) {
                commands_dirs.push(ResolvedPath::new(default_dir, ValueSource::Default));
            }
        }

        let log_file = if let Some(val) = non_empty("SKOGAI_LOG") {
            ResolvedPath::new(PathBuf::from(val), ValueSource::Env)
        } else {
            ResolvedPath::new(state_dir.path.join("run.jsonl"), ValueSource::Default)
        };

        Self {
            cwd: cwd.to_path_buf(),
            git_root,
            hub_dir,
            local_dir,
            config_dir,
            state_dir,
            system_dir,
            commands_dirs,
            commands_source,
            log_file,
            json_env: non_empty_str("SKOGAI_JSON"),
            no_color_env: non_empty_str("NO_COLOR"),
        }
    }
}

/// Walk ancestors of `cwd` (inclusive) to locate the nearest directory containing a `.git`
/// directory or file (submodules and worktrees use a `.git` file).
#[must_use]
pub fn find_git_root(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors()
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}

/// The file that marks a directory as the hub, relative to it.
pub const HUB_MARKER: &str = ".skogai/config/mise.toml";

/// Locate the hub from `cwd`: the nearest ancestor (inclusive) that has [`HUB_MARKER`].
/// Only when no ancestor has it, the nearest ancestor with any `.skogai` directory.
///
/// The marker comes first because repos vendored inside the hub (`$hub/.skogai/src/cli`)
/// have their own `.skogai/` and would otherwise shadow the hub.
#[must_use]
pub fn find_hub_dir(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors()
        .find(|dir| dir.join(HUB_MARKER).is_file())
        .or_else(|| cwd.ancestors().find(|dir| dir.join(".skogai").is_dir()))
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    fn env_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), OsString::from(*v)))
            .collect();
        move |k: &str| map.get(k).cloned()
    }

    #[test]
    fn resolves_xdg_and_git_defaults() {
        let tmp = tempdir().unwrap();
        let home = tmp.path().join("home");
        let repo = tmp.path().join("repo");
        let sub = repo.join("a/b");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::create_dir_all(&sub).unwrap();

        let ctx = SkogaiContext::discover_with(&sub, env_from(&[("HOME", home.to_str().unwrap())]));

        assert_eq!(ctx.git_root.as_deref(), Some(repo.as_path()));
        assert_eq!(ctx.local_dir.path, repo.join(".skogai"));
        assert_eq!(ctx.local_dir.source, ValueSource::Default);
        assert_eq!(ctx.config_dir.path, home.join(".config/skogai"));
        assert_eq!(ctx.config_dir.source, ValueSource::Default);
        assert_eq!(ctx.state_dir.path, home.join(".local/state/skogai"));
        assert_eq!(ctx.state_dir.source, ValueSource::Default);
        assert_eq!(ctx.system_dir.path, PathBuf::from("/etc/skogai"));
        assert_eq!(
            ctx.log_file.path,
            home.join(".local/state/skogai/run.jsonl")
        );
        assert_eq!(ctx.commands_dirs.len(), 3);
        assert_eq!(ctx.commands_dirs[0].path, repo.join(".skogai/commands"));
        assert_eq!(
            ctx.commands_dirs[1].path,
            home.join(".config/skogai/commands")
        );
        assert_eq!(
            ctx.commands_dirs[2].path,
            PathBuf::from("/etc/skogai/commands")
        );
    }

    #[test]
    fn env_overrides_and_empty_xdg_fallback() {
        let tmp = tempdir().unwrap();
        let home = tmp.path().join("home");
        let work = tmp.path().join("work");
        let custom_cmd = tmp.path().join("extra-cmds");
        let custom_hub = tmp.path().join("my-hub");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(&custom_cmd).unwrap();
        fs::create_dir_all(&custom_hub).unwrap();

        let cmds = std::env::join_paths([&custom_cmd, &custom_cmd]).unwrap();
        let ctx = SkogaiContext::discover_with(
            &work,
            env_from(&[
                ("HOME", home.to_str().unwrap()),
                ("XDG_STATE_HOME", ""),
                (
                    "XDG_CONFIG_HOME",
                    tmp.path().join("xdg-cfg").to_str().unwrap(),
                ),
                ("SKOGAI", custom_hub.to_str().unwrap()),
                (
                    "SKOGAI_SYSTEM_DIR",
                    tmp.path().join("sys").to_str().unwrap(),
                ),
                ("SKOGAI_COMMANDS", cmds.to_str().unwrap()),
                (
                    "SKOGAI_LOG",
                    tmp.path().join("custom.jsonl").to_str().unwrap(),
                ),
            ]),
        );

        assert_eq!(ctx.hub_dir.as_ref().unwrap().path, custom_hub);
        assert_eq!(ctx.hub_dir.as_ref().unwrap().source, ValueSource::Env);
        assert_eq!(ctx.config_dir.path, tmp.path().join("xdg-cfg/skogai"));
        assert_eq!(ctx.state_dir.path, home.join(".local/state/skogai"));
        assert_eq!(ctx.system_dir.path, tmp.path().join("sys"));
        assert_eq!(ctx.system_dir.source, ValueSource::Env);
        assert_eq!(ctx.log_file.path, tmp.path().join("custom.jsonl"));
        assert_eq!(ctx.log_file.source, ValueSource::Env);
        assert_eq!(ctx.commands_source, ValueSource::Env);
        // Duplicate SKOGAI_COMMANDS entry is deduplicated.
        assert_eq!(ctx.commands_dirs[0].path, custom_cmd);
        assert_eq!(ctx.commands_dirs[0].source, ValueSource::Env);
        assert_eq!(ctx.commands_dirs.len(), 4);
    }

    #[test]
    fn submodule_git_file_and_hub_ancestor_detected() {
        let tmp = tempdir().unwrap();
        let hub = tmp.path().join("hub");
        let sub = hub.join(".skogai/src/cli");
        fs::create_dir_all(&sub).unwrap();
        fs::write(
            sub.join(".git"),
            "gitdir: ../../../.git/modules/.skogai/src/cli\n",
        )
        .unwrap();

        let ctx = SkogaiContext::discover_with(&sub, env_from(&[]));
        assert_eq!(ctx.git_root.as_deref(), Some(sub.as_path()));
        assert_eq!(ctx.hub_dir.as_ref().unwrap().path, hub);
        assert_eq!(ctx.hub_dir.as_ref().unwrap().source, ValueSource::Default);
    }

    #[test]
    fn hub_marker_wins_over_nearer_skogai_dir() {
        let tmp = tempdir().unwrap();
        let hub = tmp.path().join("hub");
        let sub = hub.join(".skogai/src/cli");
        fs::create_dir_all(sub.join(".skogai/commands")).unwrap();
        fs::create_dir_all(hub.join(".skogai/config")).unwrap();
        fs::write(hub.join(HUB_MARKER), "").unwrap();

        assert_eq!(find_hub_dir(&sub).as_deref(), Some(hub.as_path()));
        assert_eq!(
            find_hub_dir(&sub.join("src")).as_deref(),
            Some(hub.as_path())
        );
    }

    #[test]
    fn hub_falls_back_to_nearest_skogai_dir_without_marker() {
        let tmp = tempdir().unwrap();
        let repo = tmp.path().join("repo");
        fs::create_dir_all(repo.join(".skogai/commands")).unwrap();
        fs::create_dir_all(repo.join("src")).unwrap();

        assert_eq!(
            find_hub_dir(&repo.join("src")).as_deref(),
            Some(repo.as_path())
        );
    }

    #[test]
    fn relative_local_dir_resolves_against_git_root() {
        let tmp = tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let nested = repo.join("nested");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::create_dir_all(&nested).unwrap();

        let ctx = SkogaiContext::discover_with(
            &nested,
            env_from(&[("SKOGAI_LOCAL_DIR", ".custom-skogai")]),
        );
        assert_eq!(ctx.local_dir.path, repo.join(".custom-skogai"));
        assert_eq!(ctx.local_dir.source, ValueSource::Env);
    }
}
