//! Usage specs for external `skogai-<name>` commands.
//!
//! `skogai usage` carries `mount run="skogai commands --usage"`, so completion asks for these
//! specs at TAB time. Each active external describes itself, nearest source first:
//!
//! 1. `skogai-<name>.usage.kdl` next to the executable if at least as new as the executable
//!    (static; nothing is executed; also used as fallback if `argc` is unavailable),
//! 2. live cached `argc --argc-export` -> KDL when the executable is an argc script, cached under
//!    `${XDG_CACHE_HOME:-$HOME/.cache}/skogai/kdl/` by canonical path + mtime + size,
//! 3. `#USAGE` comments in the executable itself, as `usage bash` scripts declare them (static),
//! 4. `skogai-<name> --usage` (self-describing; runs the extension with a timeout),
//! 5. a bare `cmd <name>` that passes every argument through.
//!
//! A spec must declare exactly one command named `<name>`; anything else falls through.

use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, UNIX_EPOCH};

use rustix::process::{Pid, Signal, kill_process_group};
use schemars::JsonSchema;
use serde::Serialize;
use usage::spec::effect::SpecCommandEffect;

use crate::argc;
use crate::ext::DiscoveredExternal;
use crate::fs::atomic_write;

/// The command `skogai usage` mounts at its root.
pub const MOUNT_RUN: &str = "skogai commands --usage";
/// Display-only synopsis for the mount; renders help and man pages without running discovery.
pub const MOUNT_SYNOPSIS: &str = "[COMMAND] [ARGS]…";
/// How long a self-describing extension gets to print its spec.
pub const EXEC_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpecSource {
    Sidecar,
    Argc,
    Script,
    Exec,
    Bare,
}

/// What one external command says about itself.
#[derive(Debug, Clone)]
pub struct ExternalSpec {
    pub name: String,
    pub source: SpecSource,
    /// KDL holding a single `cmd <name> { … }` node.
    pub kdl: String,
}

impl ExternalSpec {
    /// The parsed `cmd <name>` node.
    #[must_use]
    pub fn command(&self) -> Option<usage::SpecCommand> {
        parse(&self.kdl)
            .ok()?
            .cmd
            .subcommands
            .shift_remove(&self.name)
    }
}

/// Path of the sidecar spec for an external executable: `<exe>.usage.kdl`.
#[must_use]
pub fn sidecar_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".usage.kdl");
    PathBuf::from(s)
}

/// The sidecar of `exe`: next to it, else next to the file it links to, so linking an
/// extension into a `PATH` directory takes its spec along.
pub(crate) fn find_sidecar(exe: &Path) -> Option<PathBuf> {
    let linked = || sidecar_path(&std::fs::canonicalize(exe).unwrap_or_default());
    [sidecar_path(exe), linked()]
        .into_iter()
        .find(|path| path.is_file())
}

/// Resolve the usage spec of one external command.
#[must_use]
pub fn resolve(ext: &DiscoveredExternal) -> ExternalSpec {
    let cache_dir = kdl_cache_dir();
    resolve_with_cache(ext, cache_dir.as_deref())
}

/// Like [`resolve`], with an explicit KDL cache directory (for deterministic testing).
#[must_use]
pub fn resolve_with_cache(ext: &DiscoveredExternal, cache_dir: Option<&Path>) -> ExternalSpec {
    let sidecar = sidecar_usage(&ext.path, &ext.name);
    let is_argc = argc::is_argc_script(&ext.path);

    // (a) Sidecar when present and valid, and either not an argc script or at least as new as exe.
    if let Some(Ok(kdl)) = &sidecar
        && (!is_argc || sidecar_is_fresh(&ext.path))
    {
        return spec(&ext.name, SpecSource::Sidecar, kdl.clone());
    }

    // (b) Live cached argc -> KDL when the executable is an argc script.
    if is_argc && let Some(Ok(kdl)) = argc_usage(&ext.path, &ext.name, cache_dir) {
        return spec(&ext.name, SpecSource::Argc, kdl);
    }

    // (a-fallback) Stale sidecar still wins over bare/exec when `argc` is unavailable.
    if let Some(Ok(kdl)) = sidecar {
        return spec(&ext.name, SpecSource::Sidecar, kdl);
    }

    // (c) `#USAGE` comments embedded in a script.
    if let Some(Ok(kdl)) = script_usage(&ext.path, &ext.name) {
        return spec(&ext.name, SpecSource::Script, kdl);
    }

    // (d) Self-describing `--usage` exec.
    if let Some(kdl) = exec_usage(&ext.path).filter(|kdl| declares_only(kdl, &ext.name)) {
        return spec(&ext.name, SpecSource::Exec, kdl);
    }

    // (e) Bare pass-through.
    spec(&ext.name, SpecSource::Bare, bare_kdl(&ext.name))
}

/// Why a spec this command ships is not used, if one is broken. [`resolve`] has to fall
/// through quietly, because it answers completion; `skogai doctor` asks here. Runs nothing.
#[must_use]
pub fn broken_spec(ext: &DiscoveredExternal) -> Option<String> {
    [
        sidecar_usage(&ext.path, &ext.name),
        script_usage(&ext.path, &ext.name),
    ]
    .into_iter()
    .flatten()
    .find_map(Result::err)
}

/// Resolve every active external at once, in discovery order.
///
/// An extension may take up to [`EXEC_TIMEOUT`] to answer `--usage` and this runs at every
/// TAB, so they are asked in parallel: the slowest one sets the wait, not the sum.
#[must_use]
pub fn resolve_active(externals: &[DiscoveredExternal]) -> Vec<ExternalSpec> {
    std::thread::scope(|scope| {
        let workers: Vec<_> = externals
            .iter()
            .filter(|e| !e.shadowed)
            .map(|e| scope.spawn(move || resolve(e)))
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().ok())
            .collect()
    })
}

/// The worst any invocation of `cmd` or its subcommands can do, or `None` when one of them
/// says nothing: an unknown effect is not a safe one.
#[must_use]
pub fn worst_effect(cmd: &usage::SpecCommand) -> Option<SpecCommandEffect> {
    let mut worst = cmd.max_effect();
    let mut known = cmd.effect.is_some();
    for sub in cmd.subcommands.values() {
        let effect = worst_effect(sub);
        known &= effect.is_some();
        worst = worst.max(effect);
    }
    worst.filter(|w| known || *w == SpecCommandEffect::Destructive)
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
    check(kdl, name).is_ok()
}

fn check(kdl: &str, name: &str) -> Result<(), String> {
    let spec = parse(kdl)?;
    let found: Vec<&str> = spec.cmd.subcommands.keys().map(String::as_str).collect();
    if found == [name] {
        Ok(())
    } else {
        let found = found.join(", ");
        Err(format!("must declare only `cmd {name}`, found [{found}]"))
    }
}

fn parse(kdl: &str) -> Result<usage::Spec, String> {
    format!("bin skogai\n{kdl}")
        .parse()
        .map_err(|e: usage::error::UsageErr| e.to_string())
}

/// Pass-through spec for an external that does not describe itself.
#[must_use]
pub fn bare_kdl(name: &str) -> String {
    format!(
        "cmd {name} help=\"External command (no usage spec)\" {{\n    arg \"[ARGS]…\" required=#false var=#true\n}}\n"
    )
}

/// Read the sidecar; `None` when there is none, `Err` when it cannot be used.
fn sidecar_usage(exe: &Path, name: &str) -> Option<Result<String, String>> {
    let path = find_sidecar(exe)?;
    let kdl = std::fs::read_to_string(&path).map_err(|e| e.to_string());
    Some(
        kdl.and_then(|kdl| check(&kdl, name).map(|()| kdl))
            .map_err(|e| format!("{}: {e}", path.display())),
    )
}

/// Whether `exe`'s sidecar is at least as new as `exe`.
fn sidecar_is_fresh(exe: &Path) -> bool {
    let Some(sidecar) = find_sidecar(exe) else {
        return false;
    };
    let (Ok(exe_meta), Ok(sidecar_meta)) = (std::fs::metadata(exe), std::fs::metadata(&sidecar))
    else {
        return false;
    };
    let (Ok(exe_mtime), Ok(sidecar_mtime)) = (exe_meta.modified(), sidecar_meta.modified()) else {
        return false;
    };
    sidecar_mtime >= exe_mtime
}

/// On-disk KDL cache directory: `${XDG_CACHE_HOME:-$HOME/.cache}/skogai/kdl`.
#[must_use]
pub fn kdl_cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .filter(|v| !v.is_empty())
                .map(|home| PathBuf::from(home).join(".cache"))
        })?;
    Some(base.join("skogai").join("kdl"))
}

/// Compute the cache file path keyed by module name, canonical path, mtime, and file size.
#[must_use]
pub fn kdl_cache_path(cache_dir: &Path, name: &str, exe: &Path) -> Option<PathBuf> {
    let canonical = std::fs::canonicalize(exe).unwrap_or_else(|_| exe.to_path_buf());
    let meta = std::fs::metadata(&canonical).ok()?;
    let mtime = meta.modified().ok()?;
    let size = meta.len();

    let mut hash = Fnv1a128::new();
    hash.write(b"skogai-kdl-v1\0");
    hash.write(name.as_bytes());
    hash.write(b"\0");
    hash.write(canonical.as_os_str().as_encoded_bytes());
    hash.write(b"\0");
    match mtime.duration_since(UNIX_EPOCH) {
        Ok(d) => {
            hash.write(&[1]);
            hash.write(&d.as_secs().to_le_bytes());
            hash.write(&d.subsec_nanos().to_le_bytes());
        }
        Err(err) => {
            let d = err.duration();
            hash.write(&[0]);
            hash.write(&d.as_secs().to_le_bytes());
            hash.write(&d.subsec_nanos().to_le_bytes());
        }
    }
    hash.write(&size.to_le_bytes());

    Some(cache_dir.join(format!("{name}-{:032x}.kdl", hash.finish())))
}

/// Pure-Rust 128-bit FNV-1a hasher for deterministic cache keys.
struct Fnv1a128(u128);

impl Fnv1a128 {
    const OFFSET_BASIS: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

    const fn new() -> Self {
        Self(Self::OFFSET_BASIS)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u128::from(byte);
            self.0 = self.0.wrapping_mul(Self::PRIME);
        }
    }

    const fn finish(self) -> u128 {
        self.0
    }
}

/// Translate an argc script to KDL via `argc::export` + `argc::to_kdl`, using an on-disk cache.
/// Returns `None` when `argc` is missing so callers fall through cleanly.
fn argc_usage(exe: &Path, name: &str, cache_dir: Option<&Path>) -> Option<Result<String, String>> {
    let cache_file = cache_dir.and_then(|dir| kdl_cache_path(dir, name, exe));
    if let Some(ref path) = cache_file
        && let Ok(cached) = std::fs::read_to_string(path)
        && declares_only(&cached, name)
    {
        return Some(Ok(cached));
    }

    // Missing `argc` binary is a clean fall-through, not a broken spec.
    let export = match argc::export(exe) {
        Ok(Ok(export)) => export,
        Ok(Err(e)) => return Some(Err(format!("{}: {e}", exe.display()))),
        Err(_) => return None,
    };

    let kdl = argc::to_kdl(name, &export);
    if let Err(e) = check(&kdl, name) {
        return Some(Err(format!("{}: {e}", exe.display())));
    }
    if let Some(ref path) = cache_file {
        // Caching is best-effort: read-only cache dirs must never break completion.
        let _ = atomic_write(path, kdl.as_bytes());
    }
    Some(Ok(kdl))
}

/// Read `#USAGE` comments from a script and re-root its spec as `cmd <name>`.
///
/// Only text files are read (a NUL byte in the first 8 KiB means binary); nothing is executed.
fn script_usage(exe: &Path, name: &str) -> Option<Result<String, String>> {
    let text = std::fs::read(exe).ok()?;
    if text.iter().take(8192).any(|b| *b == 0) {
        return None;
    }
    let text = String::from_utf8(text).ok()?;
    if !text.lines().any(|l| l.trim_start().starts_with("#USAGE")) {
        return None;
    }
    let broken = |e: String| format!("{}: #USAGE comments: {e}", exe.display());
    let parsed = match usage::Spec::parse_script_str(&text) {
        Ok(parsed) => parsed,
        Err(e) => return Some(Err(broken(e.to_string()))),
    };
    let mut cmd = parsed.cmd;
    cmd.name = name.to_string();
    // These belong to the whole script, so the spec keeps them beside its root command. Under
    // `cmd <name>` they have to move onto it, or a mount never sees them.
    cmd.help = cmd.help.or(parsed.about);
    cmd.help_long = cmd.help_long.or(parsed.about_long);
    cmd.help_md = cmd.help_md.or(parsed.about_md);
    cmd.before_help = cmd.before_help.or(parsed.before_help);
    cmd.after_help = cmd.after_help.or(parsed.after_help);
    cmd.before_help_long = cmd.before_help_long.or(parsed.before_help_long);
    cmd.after_help_long = cmd.after_help_long.or(parsed.after_help_long);
    cmd.select = cmd.select.or(parsed.select);
    cmd.examples.extend(parsed.examples);
    cmd.outputs.extend(parsed.outputs);
    cmd.exit_codes.extend(parsed.exit_codes);
    cmd.complete.extend(parsed.complete);
    let mut node = usage::kdl::KdlNode::from(&cmd);
    node.autoformat();
    let kdl = node.to_string();
    Some(check(&kdl, name).map(|()| kdl).map_err(broken))
}

/// The output of every mount the specs in `kdl` declare, and of the mounts in those, by
/// their `run` command. Completion runs such a mount only below its command; whoever renders
/// the whole tree needs them all. One that fails mounts nothing.
#[must_use]
pub fn mount_outputs(kdl: &str) -> HashMap<String, String> {
    let mut outputs = HashMap::new();
    let mut runs = mounts_in(kdl);
    while !runs.is_empty() {
        let found: Vec<(String, String)> = std::thread::scope(|scope| {
            let workers: Vec<_> = runs
                .into_iter()
                .map(|run| {
                    scope.spawn(move || {
                        let out = capture(Command::new("sh").args(["-c", &run]));
                        (
                            run,
                            out.filter(|kdl| parse(kdl).is_ok()).unwrap_or_default(),
                        )
                    })
                })
                .collect();
            workers.into_iter().filter_map(|w| w.join().ok()).collect()
        });
        runs = found.iter().flat_map(|(_, kdl)| mounts_in(kdl)).collect();
        outputs.extend(found);
        runs.retain(|run| !outputs.contains_key(run));
    }
    outputs
}

fn mounts_in(kdl: &str) -> BTreeSet<String> {
    fn walk(cmd: &usage::SpecCommand, runs: &mut BTreeSet<String>) {
        runs.extend(cmd.mounts.iter().map(|mount| mount.run.clone()));
        for sub in cmd.subcommands.values() {
            walk(sub, runs);
        }
    }
    let mut runs = BTreeSet::new();
    if let Ok(spec) = parse(kdl) {
        walk(&spec.cmd, &mut runs);
    }
    runs
}

/// Run `<exe> --usage` and return its stdout when it exits 0 within [`EXEC_TIMEOUT`].
fn exec_usage(exe: &Path) -> Option<String> {
    capture(Command::new(exe).arg("--usage"))
}

/// The stdout of `command` when it exits 0 within [`EXEC_TIMEOUT`]. It runs in its own process
/// group, so a timeout also ends what it started: an editor opened by a wrapper script that
/// ignores `--usage` would otherwise stay behind, unseen, on every completion.
fn capture(command: &mut Command) -> Option<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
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
                std::thread::sleep(Duration::from_millis(1));
            }
            _ => {
                let _ = kill_process_group(Pid::from_child(&child), Signal::KILL);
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
    fn worst_effect_covers_the_tree_and_never_calls_unknown_safe() {
        let effect = |kdl: &str| {
            let name = "x".to_string();
            let source = SpecSource::Sidecar;
            let kdl = kdl.to_string();
            worst_effect(&ExternalSpec { name, source, kdl }.command().unwrap())
        };
        assert_eq!(effect("cmd x effect=read"), Some(SpecCommandEffect::Read));
        assert_eq!(effect("cmd x"), None);
        assert_eq!(
            effect("cmd x effect=read { cmd a effect=write; cmd b effect=read }"),
            Some(SpecCommandEffect::Write)
        );
        assert_eq!(
            effect("cmd x effect=read { cmd a effect=write; cmd b }"),
            None
        );
        assert_eq!(
            effect("cmd x { flag \"--wipe\" effect=destructive }"),
            Some(SpecCommandEffect::Destructive)
        );
    }

    #[test]
    fn sidecar_sits_next_to_the_executable() {
        assert_eq!(
            sidecar_path(Path::new("/x/skogai-hello")),
            PathBuf::from("/x/skogai-hello.usage.kdl")
        );
    }

    #[test]
    fn kdl_cache_key_changes_with_name_size_and_mtime() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("cache");
        let script = tmp.path().join("skogai-demo");
        std::fs::write(&script, "#!/bin/sh\n# a\n").unwrap();

        let key1 = kdl_cache_path(&cache, "demo", &script).unwrap();
        let key_other_name = kdl_cache_path(&cache, "other", &script).unwrap();
        assert_ne!(key1, key_other_name);

        // Changing content size invalidates the cache key immediately.
        std::fs::write(&script, "#!/bin/sh\n# longer content\n").unwrap();
        let key2 = kdl_cache_path(&cache, "demo", &script).unwrap();
        assert_ne!(key1, key2);

        // Changing mtime with identical size invalidates the cache key too.
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&script)
            .unwrap();
        let older = std::time::SystemTime::now() - Duration::from_secs(60);
        file.set_modified(older).unwrap();
        let key3 = kdl_cache_path(&cache, "demo", &script).unwrap();
        assert_ne!(key2, key3);
    }
}
