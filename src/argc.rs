//! argc scripts as extensions: reading their tags, and translating them to a usage spec.
//!
//! An extension written in bash is an argc script (decision `argc-for-bash-extensions`).
//! Its comment tags are its manifest. `argc --argc-export` prints them as JSON without running
//! the script, and [`to_kdl`] turns that into the sidecar the rest of skogai reads.

use std::ffi::OsStr;
use std::fmt::Write;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::error::SkogaiError;

/// Whether `exe` is a text script that hands its command line to argc.
#[must_use]
pub fn is_argc_script(exe: &Path) -> bool {
    std::fs::read(exe).is_ok_and(|bytes| {
        if bytes.iter().take(8192).any(|b| *b == 0) {
            return false;
        }
        let text = String::from_utf8_lossy(&bytes);
        text.contains("--argc-eval") || text.contains("skogai_exec")
    })
}

fn run_argc_with<F>(args: &[&OsStr], configure: F) -> Result<std::process::Output, SkogaiError>
where
    F: FnOnce(&mut Command),
{
    let mut cmd = Command::new("argc");
    cmd.args(args).stdin(Stdio::null());
    configure(&mut cmd);
    cmd.output().map_err(|e| match e.kind() {
        ErrorKind::NotFound => {
            SkogaiError::Runtime("argc not found on PATH (mise use -g argc)".to_string())
        }
        _ => SkogaiError::io("argc", e),
    })
}

fn run_argc(args: &[&OsStr]) -> Result<std::process::Output, SkogaiError> {
    run_argc_with(args, |_| {})
}

/// The tags of a script as `argc --argc-export` prints them, or argc's complaint about them.
/// Parses the script and does not run it.
pub fn export(exe: &Path) -> Result<Result<Value, String>, SkogaiError> {
    let out = run_argc(&["--argc-export".as_ref(), exe.as_os_str()])?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let first = stderr.lines().map(str::trim).find(|l| !l.is_empty());
        return Ok(Err(first.unwrap_or("argc failed").to_string()));
    }
    Ok(serde_json::from_slice(&out.stdout).map_err(|e| e.to_string()))
}

/// What argc offers for the last of `words`, as value and description. Runs the script's choice
/// functions, as completing it in a shell with argc's own completion would.
pub fn complete(
    exe: &Path,
    name: &str,
    words: &[String],
) -> Result<Vec<(String, String)>, SkogaiError> {
    complete_with_env(exe, name, words, |_| {})
}

/// Like [`complete`], letting the caller configure the child `argc` process (for example to
/// inject `SKOGAI_LIB`, `SKOGAI_MODULE`, and layered `skogai.env` for choice functions).
pub fn complete_with_env<F>(
    exe: &Path,
    name: &str,
    words: &[String],
    configure: F,
) -> Result<Vec<(String, String)>, SkogaiError>
where
    F: FnOnce(&mut Command),
{
    let command = format!("skogai-{name}");
    let mut args: Vec<&OsStr> = vec![
        "--argc-compgen".as_ref(),
        "generic".as_ref(),
        exe.as_os_str(),
        command.as_ref(),
    ];
    args.extend(words.iter().map(OsStr::new));
    let out = run_argc_with(&args, configure)?;
    let word = words.last().map_or("", String::as_str);
    Ok(candidates(&String::from_utf8_lossy(&out.stdout), word))
}

/// Read argc's `generic` candidates. argc offers only the part of the word it is completing
/// (`path` in `tool,path`) and usage wants whole words, so the rest is put back in front: the
/// part before the longest end of the word that some candidate starts with.
fn candidates(out: &str, word: &str) -> Vec<(String, String)> {
    let mut filter = None;
    let mut found = Vec::new();
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("__argc_filter=") {
            filter = Some(rest);
        } else if !line.starts_with("__argc_") && !line.is_empty() {
            let mut fields = line.split('\t');
            // A NUL after the value means "no space after this one", which usage cannot say.
            let value = fields.next().unwrap_or_default().split('\0').next();
            let about = fields.nth(1).unwrap_or_default();
            found.push((value.unwrap_or_default(), about));
        }
    }
    let split = match filter {
        Some(filter) => word.strip_suffix(filter).map_or(0, str::len),
        None => word
            .char_indices()
            .map(|(i, _)| i)
            .find(|i| {
                found
                    .iter()
                    .any(|(value, _)| value.starts_with(&word[*i..]))
            })
            .unwrap_or(word.len()),
    };
    found
        .into_iter()
        .map(|(value, about)| (format!("{}{value}", &word[..split]), about.to_string()))
        .collect()
}

// --- reading the export ----------------------------------------------------------

pub(crate) fn text<'a>(node: &'a Value, key: &str) -> &'a str {
    node[key].as_str().unwrap_or_default()
}

pub(crate) fn list<'a>(node: &'a Value, key: &str) -> &'a [Value] {
    node[key].as_array().map_or(&[], Vec::as_slice)
}

fn is(node: &Value, key: &str) -> bool {
    node[key].as_bool().unwrap_or(false)
}

/// The literal default of an option, argument or setting.
pub(crate) fn default_value(node: &Value) -> Option<&str> {
    (text(&node["default"], "type") == "Value").then(|| text(&node["default"], "value"))
}

/// What a command may change: its own tag, else the script's, else the worst of its commands
/// when it does nothing by itself. One command that says nothing makes the group unknown,
/// unless another is destructive: an unknown effect is not a safe one.
fn effect<'a>(cmd: &'a Value, script: Option<&'a str>) -> Option<&'a str> {
    if let Some(own) = cmd["metadata"]["effect"].as_str().or(script) {
        return Some(own);
    }
    let subs = list(cmd, "subcommands");
    if !cmd["command_fn"].is_null() || subs.is_empty() {
        return None;
    }
    let effects: Vec<_> = subs.iter().map(|sub| effect(sub, script)).collect();
    if effects.contains(&Some("destructive")) {
        return Some("destructive");
    }
    let known: Option<Vec<&str>> = effects.into_iter().collect();
    known.map(|e| {
        if e.contains(&"write") {
            "write"
        } else {
            "read"
        }
    })
}

// --- writing KDL -----------------------------------------------------------------

fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn quoted<'a>(values: impl Iterator<Item = &'a str>) -> String {
    values.map(quote).collect::<Vec<_>>().join(" ")
}

/// One node: a head line that grows properties, and its children.
struct Node {
    head: String,
    children: Vec<Self>,
}

impl Node {
    fn new(head: impl Into<String>) -> Self {
        Self {
            head: head.into(),
            children: Vec::new(),
        }
    }

    fn prop(mut self, key: &str, value: Option<&str>) -> Self {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            let _ = write!(self.head, " {key}={}", quote(value));
        }
        self
    }

    fn on(mut self, key: &str, set: bool) -> Self {
        if set {
            let _ = write!(self.head, " {key}=#true");
        }
        self
    }

    fn help(self, node: &Value) -> Self {
        self.prop("help", text(node, "describe").lines().next())
    }

    fn render(&self, depth: usize, out: &mut String) {
        let indent = "    ".repeat(depth);
        let _ = write!(out, "{indent}{}", self.head);
        if !self.children.is_empty() {
            out.push_str(" {\n");
            for child in &self.children {
                child.render(depth + 1, out);
            }
            let _ = write!(out, "{indent}}}");
        }
        out.push('\n');
    }
}

/// The usage spec of module `name`: one `cmd <name>` node, translated from its tags.
///
/// Left out because usage has no node for them: options with a prefix (`-D-*`), hooks,
/// `require-tools` and `dotenv`. Computed choices complete here, through `skogai __complete
/// argc`; argc still validates them when the module runs.
#[must_use]
pub fn to_kdl(name: &str, export: &Value) -> String {
    let mut out = String::new();
    let script = export["metadata"]["effect"].as_str();
    command(name, name, export, script, true).render(0, &mut out);
    out
}

fn command(module: &str, name: &str, cmd: &Value, script: Option<&str>, root: bool) -> Node {
    let subs = list(cmd, "subcommands");
    let mut node = Node::new(format!("cmd {}", quote(name))).help(cmd);
    if let Some(effect) = effect(cmd, script) {
        let _ = write!(node.head, " effect={effect}");
    }
    let idle = cmd["command_fn"].is_null() && cmd["default_subcommand"].is_null();
    node = node.on("subcommand_required", !subs.is_empty() && idle);

    let aliases = list(cmd, "aliases");
    if !root && !aliases.is_empty() {
        let names = quoted(aliases.iter().filter_map(Value::as_str));
        node.children.push(Node::new(format!("alias {names}")));
    }
    let about = text(cmd, "describe");
    if about.lines().skip(1).any(|line| !line.is_empty()) {
        let long = format!("long_help {}", quote(about));
        node.children.push(Node::new(long));
    }
    let flags = list(cmd, "flag_options").iter();
    node.children.extend(flags.filter_map(|f| flag(module, f)));
    let args = list(cmd, "positionals").iter();
    node.children.extend(args.map(|a| positional(module, a)));
    let subs = subs.iter();
    node.children
        .extend(subs.map(|sub| command(module, text(sub, "name"), sub, script, false)));
    node
}

fn flag(module: &str, flag: &Value) -> Option<Node> {
    let names: Vec<&str> = list(flag, "names")
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| {
            let bare = name.trim_start_matches('-');
            name.len() - bare.len() <= 2 && bare.starts_with(|c: char| c.is_ascii_alphanumeric())
        })
        .collect();
    let implied = is(flag, "flag") && ["help", "version"].contains(&text(flag, "id"));
    if names.is_empty() || is(flag, "prefixed") || is(flag, "inherited") || implied {
        return None;
    }
    let node = Node::new(format!("flag {}", quote(&names.join(" "))));
    if is(flag, "flag") {
        return Some(
            node.on("count", is(flag, "multiple_occurs"))
                .prop("env", flag["env"].as_str())
                .help(flag),
        );
    }

    let notations: Vec<&str> = list(flag, "notations")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let labels: Vec<String> = notations
        .iter()
        .map(|notation| {
            let label = notation.split(':').next().unwrap_or_default();
            let label = label.to_lowercase().replace(
                |c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'),
                "-",
            );
            format!("<{label}>")
        })
        .collect();
    let mut arg = Node::new(format!("arg {}", quote(&labels.join(" "))));
    if labels.len() > 1 {
        let _ = write!(arg.head, " var_min={0} var_max={0}", labels.len());
    }
    let notation = notations.first().copied().unwrap_or_default();
    arg.children.push(values(module, flag, notation));

    let mut node = node
        .on("required", is(flag, "required"))
        .on("var", is(flag, "multiple_occurs"))
        .prop("delimiter", flag["delimiter"].as_str())
        .on("require_equals", is(flag, "assigned"))
        .prop("default", default_value(flag))
        .prop("env", flag["env"].as_str())
        .help(flag);
    node.children.push(arg);
    Some(node)
}

fn positional(module: &str, arg: &Value) -> Node {
    let id = text(arg, "id");
    let shape = if is(arg, "required") {
        format!("<{id}>")
    } else {
        format!("[{id}]")
    };
    let mut node = Node::new(format!("arg {}", quote(&shape)))
        .on("var", is(arg, "multiple"))
        .prop("delimiter", arg["delimiter"].as_str());
    if is(arg, "terminated") {
        node.head.push_str(" double_dash=\"automatic\"");
    }
    let mut node = node
        .prop("default", default_value(arg))
        .prop("env", arg["env"].as_str())
        .help(arg);
    node.children
        .push(values(module, arg, text(arg, "notation")));
    node
}

/// Where the values come from: a list, the script's own function, or the file system when the
/// notation names a file. usage offers file names for anything else, argc offers nothing.
fn values(module: &str, node: &Value, notation: &str) -> Node {
    match text(&node["choice"], "type") {
        "Values" => {
            let choices = list(&node["choice"], "data").iter();
            let choices = quoted(choices.filter_map(Value::as_str));
            Node::new(format!("choices {choices}"))
        }
        "Fn" => {
            let run =
                format!("skogai __complete argc --module {module} -- {{{{ words | shell_join }}}}");
            Node::new(format!("complete run={} descriptions=#true", quote(&run)))
        }
        _ => Node::new(format!("complete type={}", quote(&path_type(notation)))),
    }
}

fn path_type(notation: &str) -> String {
    let upper = notation.to_uppercase();
    if upper.contains("DIR") || upper.contains("FOLDER") {
        return "dir".to_string();
    }
    if let Some((kind, extensions)) = upper.split_once(':')
        && ["FILE", "PATH"].contains(&kind)
    {
        let extensions = extensions.to_lowercase();
        let extensions: Vec<&str> = extensions
            .split(',')
            .map(|e| e.trim_start_matches('.'))
            .collect();
        return format!("path:{}", extensions.join(","));
    }
    if upper.contains("FILE") || upper.contains("PATH") {
        return "file".to_string();
    }
    "none".to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn pairs(out: &str, word: &str) -> Vec<String> {
        let found = candidates(out, word).into_iter();
        found.map(|(value, about)| value + "=" + &about).collect()
    }

    #[test]
    fn candidates_become_whole_words() {
        assert_eq!(
            pairs("ada\t/color:default\tFirst\nbob\n", ""),
            ["ada=First", "bob="]
        );
        // Inside a list, argc offers only what comes after the comma.
        assert_eq!(pairs("tool\t/color:default\n", "path,to"), ["path,tool="]);
        assert_eq!(pairs("__argc_filter=\na\nb\n", "x="), ["x=a=", "x=b="]);
        assert_eq!(pairs("key=\0\t/color:default\tSet\n", "k"), ["key==Set"]);
        assert_eq!(pairs("é1\n", "é"), ["é1="]);
    }

    #[test]
    fn a_silent_command_makes_the_group_unknown_but_not_a_destructive_one() {
        let group = |effects: &[Option<&str>]| {
            let subs: Vec<Value> = effects
                .iter()
                .map(|e| json!({"command_fn": "x", "metadata": {"effect": e}}))
                .collect();
            let cmd = json!({"command_fn": null, "metadata": {}, "subcommands": subs});
            effect(&cmd, None).map(str::to_string)
        };
        assert_eq!(
            group(&[Some("read"), Some("write")]).as_deref(),
            Some("write")
        );
        assert_eq!(group(&[Some("read"), None]), None);
        assert_eq!(
            group(&[Some("destructive"), None]).as_deref(),
            Some("destructive")
        );
        assert_eq!(group(&[]), None);
    }

    #[test]
    fn notations_name_file_types() {
        for (notation, kind) in [
            ("OUTDIR", "dir"),
            ("FILE:.toml,.json", "path:toml,json"),
            ("config-path", "file"),
            ("ID", "none"),
        ] {
            assert_eq!(path_type(notation), kind);
        }
    }

    #[test]
    fn strings_survive_kdl() {
        let raw = "a \"quoted\" \\ line\n\ttab \u{1b}";
        let kdl = format!("cmd x help={}", quote(raw));
        let spec: usage::Spec = format!("bin b\n{kdl}").parse().unwrap();
        assert_eq!(spec.cmd.subcommands["x"].help.as_deref(), Some(raw));
    }

    #[test]
    fn is_argc_script_detects_eval_and_skogai_exec_and_rejects_binaries() {
        let tmp = tempfile::tempdir().unwrap();
        let legacy = tmp.path().join("legacy");
        std::fs::write(
            &legacy,
            "#!/usr/bin/env bash\neval \"$(argc --argc-eval \"$0\" \"$@\")\"\n",
        )
        .unwrap();
        assert!(is_argc_script(&legacy));

        let framework = tmp.path().join("framework");
        std::fs::write(
            &framework,
            "#!/usr/bin/env bash\nsource \"${SKOGAI_LIB:?}/module.sh\"\nskogai_exec \"$0\" \"$@\"\n",
        )
        .unwrap();
        assert!(is_argc_script(&framework));

        let plain = tmp.path().join("plain");
        std::fs::write(&plain, "#!/bin/sh\necho hi\n").unwrap();
        assert!(!is_argc_script(&plain));

        let binary = tmp.path().join("binary");
        std::fs::write(&binary, b"\x7fELF\x00skogai_exec--argc-eval").unwrap();
        assert!(!is_argc_script(&binary));
    }
}
