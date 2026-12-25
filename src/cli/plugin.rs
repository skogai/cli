//! `skogai plugin path <name>`: where this skogai's copy of a Claude Code plugin is.
//!
//! Plugins ship next to the binary, so a marketplace entry that runs this command follows
//! the installed version.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};

use crate::error::{ExitStatus, SkogaiError};
use crate::ext::is_valid_command_name;

/// The name the marketplace in `.claude-plugin/marketplace.json` goes by.
pub const MARKETPLACE: &str = "skogai";
/// The repository it is added from.
pub const MARKETPLACE_REPO: &str = "skogai/cli";

const MANIFEST: &str = ".claude-plugin/plugin.json";

#[derive(Debug, Args)]
pub struct PluginArgs {
    #[command(subcommand)]
    pub command: PluginCommand,
}

#[derive(Debug, Subcommand)]
pub enum PluginCommand {
    /// Print the directory of a Claude Code plugin that ships with this skogai
    Path(PluginPathArgs),
}

#[derive(Debug, Args)]
pub struct PluginPathArgs {
    /// Plugin name
    #[arg(value_name = "PLUGIN")]
    pub name: String,
}

/// The `plugins/` directories that belong to the executable at `exe`, nearest first.
fn plugin_roots(exe: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = exe.parent() {
        // A release archive, and so a mise install, has plugins/ beside the binary.
        roots.push(dir.join("plugins"));
        // scripts/install.sh: <prefix>/bin/skogai and <prefix>/share/skogai/plugins.
        if let Some(prefix) = dir.parent() {
            roots.push(prefix.join("share/skogai/plugins"));
        }
    }
    // A debug build uses the checkout it was built from.
    if cfg!(debug_assertions) {
        roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins"));
    }
    roots
}

fn installed_roots() -> Vec<PathBuf> {
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    // mise runs the binary through a link; the plugins are beside the real file.
    plugin_roots(&exe.canonicalize().unwrap_or(exe))
}

fn find_plugin(roots: &[PathBuf], name: &str) -> Option<PathBuf> {
    // The name is joined onto a path, so it has to be a plain one.
    if !is_valid_command_name(name) {
        return None;
    }
    roots
        .iter()
        .map(|root| root.join(name))
        .find(|dir| dir.join(MANIFEST).is_file())
}

/// Every plugin that ships with this binary, for completion.
pub(crate) fn names() -> Vec<String> {
    let mut names: Vec<String> = installed_roots()
        .iter()
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join(MANIFEST).is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The version of the plugin `name` that ships with this binary.
pub(crate) fn shipped_version(name: &str) -> Option<String> {
    let manifest = find_plugin(&installed_roots(), name)?.join(MANIFEST);
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(manifest).ok()?).ok()?;
    manifest["version"].as_str().map(str::to_string)
}

pub fn run(args: &PluginArgs) -> Result<ExitStatus, SkogaiError> {
    let PluginCommand::Path(path_args) = &args.command;
    let roots = installed_roots();
    let Some(dir) = find_plugin(&roots, &path_args.name) else {
        let known = names();
        let known = if known.is_empty() {
            "this skogai was installed without its plugins".to_string()
        } else {
            format!("plugins: {}", known.join(", "))
        };
        return Err(SkogaiError::Usage(format!(
            "no such plugin: {} ({known})",
            path_args.name
        )));
    };
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", dir.display()).map_err(|e| SkogaiError::Io {
        path: None,
        source: e,
    })?;
    Ok(ExitStatus::Ok)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    fn add_plugin(root: &Path, name: &str) -> PathBuf {
        let dir = root.join(name);
        fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
        fs::write(dir.join(MANIFEST), "{}").unwrap();
        dir
    }

    #[test]
    fn finds_plugins_beside_the_binary_and_under_share() {
        let tmp = tempdir().unwrap();
        let beside = add_plugin(&tmp.path().join("mise/plugins"), "demo");
        let shared = add_plugin(&tmp.path().join("usr/share/skogai/plugins"), "demo");

        let mise = plugin_roots(&tmp.path().join("mise/skogai"));
        assert_eq!(find_plugin(&mise, "demo"), Some(beside));
        let prefix = plugin_roots(&tmp.path().join("usr/bin/skogai"));
        assert_eq!(find_plugin(&prefix, "demo"), Some(shared));
    }

    #[test]
    fn refuses_names_that_leave_the_plugins_directory() {
        let tmp = tempdir().unwrap();
        add_plugin(tmp.path(), "outside");
        let roots = [tmp.path().join("plugins")];
        for name in ["../outside", "/outside", "", ".", "missing"] {
            assert_eq!(find_plugin(&roots, name), None, "{name:?}");
        }
    }
}
