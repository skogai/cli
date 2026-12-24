//! `skogai module` with a fake `argc` that replays what argc 1.25.0 printed for
//! `tests/fixtures/skogai-notes`: CI has no argc, and a skipped test looks like a passing one.
//! Refresh with `argc --argc-export tests/fixtures/skogai-notes | jq .`.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::{TempDir, tempdir};

const SCRIPT: &str = include_str!("fixtures/skogai-notes");
const EXPORT: &str = include_str!("fixtures/notes.export.json");

struct Fixture {
    tmp: TempDir,
    commands: PathBuf,
}

fn write_script(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Fixture {
    fn new() -> Self {
        let tmp = tempdir().unwrap();
        let commands = tmp.path().join("commands");
        write_script(&commands.join("skogai-notes"), SCRIPT);
        let fixture = Self { tmp, commands };
        fixture.export(EXPORT);
        write_script(
            &fixture.path("bin/argc"),
            "#!/bin/sh\ncase $1 in\n--argc-export) cat \"$EXPORT\" ;;\n--argc-compgen) shift 4; printf '%s\\t/color:default\\t%s\\n' ada \"$*\" ;;\n*) exit 9 ;;\nesac\n",
        );
        fixture
    }

    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn export(&self, json: &str) {
        fs::write(self.path("export.json"), json).unwrap();
    }

    fn sidecar(&self) -> PathBuf {
        self.commands.join("skogai-notes.usage.kdl")
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_skogai"));
        for (key, _) in std::env::vars_os() {
            let name = key.to_string_lossy();
            if name.starts_with("SKOGAI") || name.starts_with("XDG_") {
                cmd.env_remove(&key);
            }
        }
        cmd.current_dir(self.tmp.path())
            .env("HOME", self.tmp.path())
            .env("SKOGAI_SYSTEM_DIR", self.path("system"))
            .env("SKOGAI_COMMANDS", &self.commands)
            .env("EXPORT", self.path("export.json"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.path("bin").display()),
            )
            .args(args)
            .output()
            .unwrap()
    }

    fn findings(&self) -> Vec<(String, String)> {
        let out = self.run(&["--json", "module", "check"]);
        assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        let field = |f: &Value, key: &str| f[key].as_str().unwrap().to_string();
        let findings = report["findings"].as_array().unwrap().iter();
        findings
            .map(|f| (field(f, "level"), field(f, "message")))
            .collect()
    }
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}

#[test]
fn kdl_carries_the_tags_and_skogai_reads_it_back() {
    let fx = Fixture::new();
    let kdl = stdout(&fx.run(&["module", "kdl", "notes"]));
    let spec: usage::Spec = format!("bin skogai\n{kdl}").parse().expect("valid usage");
    let notes = &spec.cmd.subcommands["notes"];
    assert_eq!(notes.help.as_deref(), Some("Keep notes"));
    assert!(notes.subcommand_required);
    let add = &notes.subcommands["add"];
    assert_eq!(add.aliases, ["a"]);
    assert_eq!(add.args[0].name, "title");
    for line in [
        r#"flag "--tag" var=#true delimiter="," help="Tags""#,
        r#"choices "work" "home""#,
        r#"complete type="path:md""#,
        r#"flag "-f --force" env="NOTES_FORCE" help="Overwrite""#,
        r#"arg "<key> <value>" var_min=2 var_max=2"#,
        r#"flag "--lines" default="20" help="How many""#,
        r#"complete run="skogai __complete argc --module notes -- {{ words | shell_join }}" descriptions=#true"#,
    ] {
        assert!(kdl.contains(line), "missing {line} in:\n{kdl}");
    }

    let out = fx.run(&["module", "kdl", "--all", "--write"]);
    assert_eq!(stdout(&out).trim(), fx.sidecar().display().to_string());
    assert_eq!(fs::read_to_string(fx.sidecar()).unwrap(), kdl);
    let listed = stdout(&fx.run(&["commands"]));
    let line = listed.lines().find(|l| l.starts_with("notes ")).unwrap();
    assert!(line.contains("write") && line.contains("Keep notes"));
}

#[test]
fn check_follows_the_sidecar() {
    let fx = Fixture::new();
    let found = fx.findings();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].0 == "warn" && found[0].1.contains("no usage sidecar"));

    fx.run(&["module", "kdl", "--write", "notes"]);
    assert_eq!(fx.findings(), []);
    let out = fx.run(&["module", "check"]);
    assert_eq!(stdout(&out), "");
    assert!(stderr(&out).contains("no findings: notes"));

    fx.export(&EXPORT.replace("Keep notes", "Keep better notes"));
    let found = fx.findings();
    assert!(
        found[0].0 == "error" && found[0].1.contains("out of date"),
        "{found:?}"
    );
    let strict = fx.run(&["module", "check", "--strict"]);
    assert_eq!(strict.status.code(), Some(3));
}

#[test]
fn check_finds_what_argc_accepts_silently() {
    let fx = Fixture::new();
    let mut export: Value = serde_json::from_str(EXPORT).unwrap();
    export["describe"] = "".into();
    export["envs"] = serde_json::json!([
        {"id": "SKOGAI_OTHER_KEY", "default": null},
        {"id": "SKOGAI_NOTES_KEY", "default": null},
        {"id": "SKOGAI_JSON", "default": null}
    ]);
    export["require_tools"] = serde_json::json!(["no-such-tool"]);
    let add = &mut export["subcommands"][0];
    add["command_fn"] = "test".into();
    add["metadata"]["effect"] = "sideways".into();
    export["subcommands"][1]["metadata"] = serde_json::json!({});
    export["subcommands"][1]["flag_options"][0]["default"]["value"] = "20[`fn`]".into();
    fx.export(&export.to_string());
    let old_ending = "eval \"$(argc --argc-eval \"$0\" \"$@\")\"\n";
    write_script(
        &fx.commands.join("skogai-notes"),
        &format!("#!/usr/bin/env bash\n{old_ending}"),
    );

    let found = fx.findings();
    for (level, message) in [
        ("error", "no @describe"),
        ("error", "SKOGAI_OTHER_KEY must start with SKOGAI_NOTES_"),
        ("error", "add: effect sideways"),
        ("error", "test() replaces the bash builtin"),
        ("error", "show, lines: argc took 20[`fn`]"),
        ("warn", "show: no @meta effect"),
        ("warn", "no-such-tool is not on PATH"),
        ("warn", "a rejected command line exits 1"),
        ("warn", "no usage sidecar"),
    ] {
        let hit = |(l, m): &(String, String)| l == level && m.contains(message);
        assert!(found.iter().any(hit), "no {level} {message} in {found:#?}");
    }
    assert_eq!(found.len(), 9, "{found:#?}");
}

#[test]
fn completion_asks_argc_about_the_words_after_the_module() {
    let fx = Fixture::new();
    let words = ["--module", "notes", "--", "skogai", "notes", "show", ""];
    let out = fx.run(&[&["__complete", "argc"], &words[..]].concat());
    assert_eq!(stdout(&out), "ada:show \n");
    let out = fx.run(&["__complete", "argc-modules"]);
    assert!(stdout(&out).starts_with("notes:"));
}

#[test]
fn wrong_modules_are_usage_errors() {
    let fx = Fixture::new();
    write_script(&fx.commands.join("skogai-plain"), "#!/bin/sh\n");
    for args in [
        &["module", "kdl"][..],
        &["module", "kdl", "nope"],
        &["module", "kdl", "./nope"],
        &["module", "check", "plain"],
        &["module", "new", "Bad_Name"],
        &["module", "new", "doctor"],
        &["module", "new", "--argc", "--dir", "commands", "notes"],
    ] {
        let out = fx.run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
        assert_eq!(stdout(&out), "", "{args:?}");
    }
    fs::remove_file(fx.path("bin/argc")).unwrap();
    let out = fx.run(&["module", "kdl", "notes"]);
    // An argc in /usr/bin would answer for real, which is as good.
    if !Path::new("/usr/bin/argc").exists() {
        assert_eq!(out.status.code(), Some(1));
        assert!(stderr(&out).contains("argc not found"));
    }
}

#[test]
fn new_folder_copies_the_template_and_links_the_runner() {
    let fx = Fixture::new();
    // Without a runner there is nothing to link to.
    let out = fx.run(&["module", "new", "fresh"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("--argc"));

    write_script(&fx.commands.join("module"), "#!/bin/sh\necho \"$0\"\n");
    let template = fx.commands.join("module.template");
    write_script(
        &template.join("health.d/example"),
        "#!/bin/sh\necho {{name}}\n",
    );
    fs::write(template.join("README.md"), "# {{name}}\n").unwrap();

    let out = fx.run(&["module", "new", "fresh"]);
    let folder = fx.commands.join("fresh");
    assert_eq!(stdout(&out).trim(), folder.display().to_string());
    let part = folder.join("health.d/example");
    assert!(fs::read_to_string(&part).unwrap().contains("echo fresh"));
    assert_eq!(
        fs::metadata(&part).unwrap().permissions().mode() & 0o111,
        0o111
    );
    let link = fs::read_link(fx.commands.join("skogai-fresh")).unwrap();
    assert_eq!(link, Path::new("module"));
    let again = fx.run(&["module", "new", "fresh"]);
    assert_eq!(again.status.code(), Some(2));

    // A folder dropped in elsewhere is kept, filled in, and linked by absolute path.
    let elsewhere = fx.path("elsewhere");
    write_script(
        &elsewhere.join("mine/hello"),
        "#!/bin/sh\necho hi {{name}}\n",
    );
    let out = fx.run(&["module", "new", "mine", "--dir", "elsewhere"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let hello = fs::read_to_string(elsewhere.join("mine/hello")).unwrap();
    assert!(hello.contains("echo hi mine"));
    assert!(!elsewhere.join("mine/health.d").exists());
    let link = fs::read_link(elsewhere.join("skogai-mine")).unwrap();
    assert!(link.is_absolute() && link.ends_with("commands/module"));
}

#[test]
fn new_argc_writes_an_executable_script_with_its_sidecar() {
    let fx = Fixture::new();
    let out = fx.run(&["module", "new", "--argc", "todo"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let script = PathBuf::from(stdout(&out).trim());
    assert_eq!(script, fx.path(".config/skogai/commands/skogai-todo"));
    let text = fs::read_to_string(&script).unwrap();
    assert!(text.contains("@meta binname skogai todo") && !text.contains("{{name}}"));
    assert_eq!(
        fs::metadata(&script).unwrap().permissions().mode() & 0o777,
        0o755
    );
    let sidecar = script.with_file_name("skogai-todo.usage.kdl");
    assert!(
        fs::read_to_string(sidecar)
            .unwrap()
            .starts_with("cmd \"todo\"")
    );
}
