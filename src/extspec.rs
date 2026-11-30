//! Usage specs for external `skogai-<name>` commands.
//!
//! `skogai usage` carries `mount run="skogai commands --usage"`, so completion asks for these
//! specs at TAB time. Each active external describes itself, nearest source first:
//!
//! 1. `skogai-<name>.usage.kdl` next to the executable (static; nothing is executed),
//! 2. `#USAGE` comments in the executable itself, as `usage bash` scripts declare them (static),
//! 3. `skogai-<name> --usage` (self-describing; runs the extension with a timeout),
//! 4. a bare `cmd <name>` that passes every argument through.
//!
//! A spec must declare exactly one command named `<name>`; anything else falls through.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::ext::DiscoveredExternal;

/// The command `skogai usage` mounts at its root.
pub const MOUNT_RUN: &str = "skogai commands --usage";
/// Display-only synopsis for the mount; renders help and man pages without running discovery.
pub const MOUNT_SYNOPSIS: &str = "[COMMAND] [ARGS]…";
/// How long a self-describing extension gets to print its spec.
pub const EXEC_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecSource {
    Sidecar,
    Script,
    Exec,
    Bare,
}

#[derive(Debug, Clone)]
pub struct ExternalSpec {
    pub name: String,
    pub source: SpecSource,
    /// KDL holding a single `cmd <name> { … }` node.
    pub kdl: String,
}

/// Path of the sidecar spec for an external executable: `<exe>.usage.kdl`.
#[must_use]
pub fn sidecar_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".usage.kdl");
    PathBuf::from(s)
}

/// Resolve the usage spec of one external command.
#[must_use]
pub fn resolve(ext: &DiscoveredExternal) -> ExternalSpec {
    let sidecar = std::fs::read_to_string(sidecar_path(&ext.path))
        .ok()
        .filter(|kdl| declares_only(kdl, &ext.name));
    if let Some(kdl) = sidecar {
        return spec(&ext.name, SpecSource::Sidecar, kdl);
    }
    if let Some(kdl) = script_usage(&ext.path, &ext.name) {
        return spec(&ext.name, SpecSource::Script, kdl);
    }
    if let Some(kdl) = exec_usage(&ext.path).filter(|kdl| declares_only(kdl, &ext.name)) {
        return spec(&ext.name, SpecSource::Exec, kdl);
    }
    spec(&ext.name, SpecSource::Bare, bare_kdl(&ext.name))
}

fn spec(name: &str, source: SpecSource, kdl: String) -> ExternalSpec {
    let mut kdl = kdl.trim().to_string();
    kdl.push('\n');
    ExternalSpec {
        name: name.to_string(),
        source,
        kdl,
    }
}

/// Whether `kdl` parses as a usage spec declaring exactly one command, `name`.
#[must_use]
pub fn declares_only(kdl: &str, name: &str) -> bool {
    let Ok(parsed) = format!("bin skogai\n{kdl}").parse::<usage::Spec>() else {
        return false;
    };
    parsed.cmd.subcommands.len() == 1 && parsed.cmd.subcommands.contains_key(name)
}

/// Pass-through spec for an external that does not describe itself.
#[must_use]
pub fn bare_kdl(name: &str) -> String {
    format!(
        "cmd {name} help=\"External command (no usage spec)\" {{\n    arg \"[ARGS]…\" required=#false var=#true\n}}\n"
    )
}

/// Read `#USAGE` comments from a script and re-root its spec as `cmd <name>`.
///
/// Only text files are read (a NUL byte in the first 8 KiB means binary); nothing is executed.
fn script_usage(exe: &Path, name: &str) -> Option<String> {
    let text = std::fs::read(exe).ok()?;
    if text.iter().take(8192).any(|b| *b == 0) {
        return None;
    }
    let text = String::from_utf8(text).ok()?;
    if !text.lines().any(|l| l.trim_start().starts_with("#USAGE")) {
        return None;
    }
    let parsed = usage::Spec::parse_script_str(&text).ok()?;
    let mut cmd = parsed.cmd;
    cmd.name = name.to_string();
    if cmd.help.is_none() {
        cmd.help = parsed.about;
    }
    let mut node = usage::kdl::KdlNode::from(&cmd);
    node.autoformat();
    let kdl = node.to_string();
    declares_only(&kdl, name).then_some(kdl)
}

/// Run `<exe> --usage` and return its stdout when it exits 0 within [`EXEC_TIMEOUT`].
fn exec_usage(exe: &Path) -> Option<String> {
    let mut child = Command::new(exe)
        .arg("--usage")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = String::new();
        stdout.read_to_string(&mut buf).ok().map(|_| buf)
    });

    let deadline = Instant::now() + EXEC_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let out = reader.join().ok()??;
    status.success().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declares_only_requires_exactly_the_named_command() {
        assert!(declares_only("cmd hello help=\"hi\"", "hello"));
        assert!(!declares_only("cmd other", "hello"));
        assert!(!declares_only("cmd hello\ncmd extra", "hello"));
        assert!(!declares_only("not { valid kdl", "hello"));
        assert!(!declares_only("", "hello"));
    }

    #[test]
    fn bare_spec_is_a_valid_passthrough() {
        let kdl = bare_kdl("foo-bar");
        assert!(declares_only(&kdl, "foo-bar"));
    }

    #[test]
    fn sidecar_sits_next_to_the_executable() {
        assert_eq!(
            sidecar_path(Path::new("/x/skogai-hello")),
            PathBuf::from("/x/skogai-hello.usage.kdl")
        );
    }
}
