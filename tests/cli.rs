use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::tempdir;

const LOG_FIXTURE: &str = r#"{"ts":"2026-11-06T15:49:54.214Z","event":"check","input":{"file":"hello.md","verdict":"valid","reasons":[],"f001":[]},"id":"00000001-0000-4000-8000-000000000001","run":"c0de0001-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"ok"}
{"ts":"2026-11-06T15:49:54.739Z","event":"exec","input":{"exit":0,"image":"skogai-runner-dev","staged":["greeting.txt"],"missing":[]},"id":"00000001-0000-4000-8000-000000000002","run":"c0de0001-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"ok"}
{"ts":"2026-11-06T15:49:54.756Z","event":"apply","action":"applied greeting.txt","input":{"path":"greeting.txt"},"id":"00000001-0000-4000-8000-000000000003","run":"c0de0001-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"ok"}
{"ts":"2026-11-06T15:49:54.774Z","event":"end","action":"applied greeting.txt","input":{"module":"hello.md","name":"hello","verdict":"applied","reasons":[],"f001":[],"changed":["greeting.txt"]},"id":"00000001-0000-4000-8000-000000000004","run":"c0de0001-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"ok"}
{"ts":"2026-11-06T15:49:54.950Z","event":"check","input":{"file":"hello.md","verdict":"valid","reasons":[],"f001":[]},"id":"00000002-0000-4000-8000-000000000001","run":"c0de0002-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"ok"}
{"ts":"2026-11-06T15:49:55.430Z","event":"exec","input":{"exit":0,"image":"skogai-runner-dev","staged":["greeting.txt"],"missing":[]},"id":"00000002-0000-4000-8000-000000000002","run":"c0de0002-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"ok"}
{"ts":"2026-11-06T15:49:56.001Z","event":"check","input":{"file":"bad.md","verdict":"invalid","reasons":["write-not-owned"],"f001":[]},"id":"00000003-0000-4000-8000-000000000001","run":"d00d0003-5cfa-471b-b570-61810db65c39","module":"other","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"rejected"}
{"ts":"2026-11-06T15:49:56.1
{"ts":"2026-11-06T15:49:55.438Z","event":"apply","input":{"path":"greeting.txt"},"id":"00000002-0000-4000-8000-000000000003","run":"c0de0002-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"unchanged"}
{"ts":"2026-11-06T15:49:55.455Z","event":"end","input":{"module":"hello.md","name":"hello","verdict":"unchanged","reasons":[],"f001":[],"changed":[]},"id":"00000002-0000-4000-8000-000000000004","run":"c0de0002-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"unchanged"}
{"ts":"2026-11-06T15:49:56.020Z","event":"end","input":{"module":"bad.md","name":"bad","verdict":"invalid","reasons":["write-not-owned"],"f001":[]},"id":"00000003-0000-4000-8000-000000000002","run":"d00d0003-5cfa-471b-b570-61810db65c39","module":"other","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"rejected"}
{"ts":"2026-11-06T15:49:57.000Z","event":"check","input":{"file":"hello.md","verdict":"valid","reasons":[],"f001":[]},"id":"00000004-0000-4000-8000-000000000001","run":"e1e10004-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"ok"}
{"ts":"2026-11-06T15:49:57.400Z","event":"exec","input":{"exit":0,"image":"skogai-runner-dev","staged":["greeting.txt"],"missing":[]},"id":"00000004-0000-4000-8000-000000000002","run":"e1e10004-5cfa-471b-b570-61810db65c39","module":"hello","revision":"85bddba439d0fe1807c3df106248a0669141f26601fe90d23e70037060f8ecd9","outcome":"ok"}
"#;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_skogai")
}

/// Build an isolated command with all SkogAI and XDG env vars cleared.
fn isolated_cmd(cwd: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(bin());
    cmd.current_dir(cwd)
        .env("HOME", home)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_STATE_HOME")
        .env_remove("SKOGAI")
        .env_remove("SKOGAI_LOCAL_DIR")
        .env_remove("SKOGAI_CONFIG_DIR")
        .env_remove("SKOGAI_STATE_DIR")
        .env_remove("SKOGAI_SYSTEM_DIR")
        .env_remove("SKOGAI_COMMANDS")
        .env_remove("SKOGAI_LOG")
        .env_remove("SKOGAI_JSON")
        .env_remove("SKOGAI_QUIET")
        .env_remove("SKOGAI_VERBOSE")
        .env_remove("SKOGAI_COLOR")
        .env_remove("SKOGAI_AGENT")
        .env_remove("NO_COLOR")
        .env_remove("MISE_SHELL")
        .env_remove("__MISE_SESSION")
        .env_remove("__MISE_DIFF")
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("SHELL");
    cmd
}

fn stdout_str(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("stdout utf-8")
}

fn stderr_str(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).expect("stderr utf-8")
}

#[test]
fn usage_spec_roundtrips_and_validates_with_usage_cli() {
    let tmp = tempdir().unwrap();
    let out = isolated_cmd(tmp.path(), tmp.path())
        .arg("usage")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    let kdl = stdout_str(&out);

    assert!(kdl.contains("bin skogai") || kdl.contains("bin \"skogai\""));
    assert!(kdl.contains("effect=read"));
    assert!(kdl.contains("env=SKOGAI_JSON") || kdl.contains("env=\"SKOGAI_JSON\""));
    assert!(kdl.contains("env=SKOGAI_LOG") || kdl.contains("env=\"SKOGAI_LOG\""));

    // Parse back through usage-lib itself.
    let parsed: usage::Spec = kdl.parse().expect("usage-lib should re-parse emitted KDL");
    assert_eq!(parsed.bin, "skogai");
    for name in ["usage", "env", "doctor", "commands", "log"] {
        assert_eq!(
            parsed.cmd.subcommands[name].effect,
            Some(usage::spec::effect::SpecCommandEffect::Read),
            "command {name} should declare effect=read"
        );
    }
    assert!(parsed.cmd.subcommands["manpage"].hide);

    // Validate against the installed `usage` CLI if available.
    if let Ok(check) = Command::new("usage").arg("--version").output()
        && check.status.success()
    {
        let spec_file = tmp.path().join("skogai.usage.kdl");
        fs::write(&spec_file, &kdl).unwrap();
        let lint = Command::new("usage")
            .args(["lint", "--warnings-as-errors", spec_file.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(
            lint.status.success(),
            "usage lint failed:\nstdout: {}\nstderr: {}",
            stdout_str(&lint),
            stderr_str(&lint)
        );
    }
}

#[test]
fn manpage_renders_valid_troff_and_hides_internal_commands() {
    let tmp = tempdir().unwrap();
    let out = isolated_cmd(tmp.path(), tmp.path())
        .arg("manpage")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    let page = stdout_str(&out);

    assert!(page.starts_with(".TH SKOGAI 1"), "manpage:\n{page}");
    assert!(page.contains(".SH NAME"));
    assert!(page.contains(".SH SYNOPSIS"));
    assert!(page.contains(".SH OPTIONS"));
    assert!(page.contains(".SH COMMANDS"));
    assert!(page.contains(".SH \"EXIT STATUS\""));
    assert!(page.contains(".SH LICENSE"));
    assert!(page.contains(".SH SOURCE"));
    assert!(page.contains("SKOGAI_JSON"));
    assert!(page.contains("SKOGAI_LOG"));
    assert!(page.contains("SKOGAI_COMMANDS"), "env nodes are rendered");
    assert!(page.contains("skogai log show c0de0001"), "so are examples");
    assert!(!page.contains("__complete"));
    assert!(
        !page.contains("\\fBmanpage\\fR"),
        "hidden manpage command must not appear in COMMANDS"
    );
}

#[test]
fn env_command_reports_sources_and_never_leaks_secrets() {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let repo = tmp.path().join("repo");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(repo.join(".git")).unwrap();

    let out = isolated_cmd(&repo, &home)
        .env("SKOGAI_CONFIG_DIR", tmp.path().join("custom-cfg"))
        .env("MY_TEST_SECRET", "super-secret-value-12345")
        .env("AWS_SECRET_ACCESS_KEY", "also-secret-67890")
        .args(["--json", "env"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    let text = stdout_str(&out);
    assert!(!text.contains("super-secret-value-12345"));
    assert!(!text.contains("also-secret-67890"));
    assert!(!text.contains("MY_TEST_SECRET"));

    let val: Value = serde_json::from_str(&text).unwrap();
    let entries = val["entries"].as_array().unwrap();
    let cfg = entries
        .iter()
        .find(|e| e["key"] == "SKOGAI_CONFIG_DIR")
        .unwrap();
    assert_eq!(cfg["source"], "env");
    assert_eq!(
        cfg["value"].as_str().unwrap(),
        tmp.path().join("custom-cfg").to_str().unwrap()
    );

    let json_entry = entries.iter().find(|e| e["key"] == "SKOGAI_JSON").unwrap();
    assert_eq!(json_entry["source"], "flag");
    assert_eq!(json_entry["value"], "true");

    // Human output also succeeds cleanly.
    let human = isolated_cmd(&repo, &home).arg("env").output().unwrap();
    assert_eq!(human.status.code(), Some(0));
    assert!(stdout_str(&human).contains("SKOGAI_LOCAL_DIR"));
}

#[test]
fn doctor_normal_vs_strict_exit_codes() {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let bad_local = tmp.path().join("not-a-dir");
    fs::create_dir_all(&home).unwrap();
    fs::write(&bad_local, "file not dir").unwrap();

    // Non-strict doctor returns exit 0 even with a required failure ("rejection is a value").
    let normal = isolated_cmd(tmp.path(), &home)
        .env("SKOGAI_LOCAL_DIR", &bad_local)
        .args(["--json", "doctor"])
        .output()
        .unwrap();
    assert_eq!(
        normal.status.code(),
        Some(0),
        "stderr: {}",
        stderr_str(&normal)
    );
    let report: Value = serde_json::from_str(&stdout_str(&normal)).unwrap();
    assert_eq!(report["verdict"], "fail");

    // Strict doctor exits 3 on required failure.
    let strict = isolated_cmd(tmp.path(), &home)
        .env("SKOGAI_LOCAL_DIR", &bad_local)
        .args(["--json", "doctor", "--strict"])
        .output()
        .unwrap();
    assert_eq!(strict.status.code(), Some(3));
    let strict_report: Value = serde_json::from_str(&stdout_str(&strict)).unwrap();
    assert_eq!(strict_report["verdict"], "fail");
    assert_eq!(strict_report["strict"], true);

    // Healthy isolated environment with git on PATH passes strict doctor,
    // and SKOGAI_SYSTEM_DIR reports `(env)` rather than `(default)`.
    let hub = tmp.path().join("hub");
    fs::create_dir_all(hub.join(".skogai")).unwrap();
    let custom_sys = tmp.path().join("sys");
    let ok = isolated_cmd(&hub, &home)
        .env("SKOGAI", &hub)
        .env("SKOGAI_SYSTEM_DIR", &custom_sys)
        .args(["--json", "doctor", "--strict"])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0), "stdout: {}", stdout_str(&ok));
    let ok_report: Value = serde_json::from_str(&stdout_str(&ok)).unwrap();
    let sys_check = ok_report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "system_dir")
        .unwrap();
    assert!(
        sys_check["detail"]
            .as_str()
            .unwrap()
            .contains("(not created yet, env)"),
        "expected env attribution for SKOGAI_SYSTEM_DIR: {sys_check}"
    );

    // Non-NotFound metadata error (e.g. ENOTDIR via regular file as parent) fails doctor.
    let bad_log = bad_local.join("run.jsonl");
    let enotdir = isolated_cmd(&hub, &home)
        .env("SKOGAI", &hub)
        .env("SKOGAI_LOG", &bad_log)
        .args(["--json", "doctor", "--strict"])
        .output()
        .unwrap();
    assert_eq!(enotdir.status.code(), Some(3));
    let enotdir_report: Value = serde_json::from_str(&stdout_str(&enotdir)).unwrap();
    let log_check = enotdir_report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "log_file")
        .unwrap();
    assert_eq!(log_check["status"], "fail");
    assert_eq!(log_check["required"], true);
}

#[test]
fn log_runs_and_show_match_runner_contract() {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let state = tmp.path().join("state");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&state).unwrap();

    let log_file = tmp.path().join("run.jsonl");
    fs::write(&log_file, LOG_FIXTURE).unwrap();
    let before = fs::read(&log_file).unwrap();

    // 1. `log runs` returns 4 compact JSONL lines in first-seen order with exact key order.
    let runs_out = isolated_cmd(tmp.path(), &home)
        .args(["log", "runs", "--log", log_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(runs_out.status.code(), Some(0));
    assert_eq!(
        stderr_str(&runs_out).trim(),
        format!("skipped 1 unreadable lines: {}", log_file.display())
    );
    let runs_stdout = stdout_str(&runs_out);
    let lines: Vec<&str> = runs_stdout.lines().collect();
    assert_eq!(lines.len(), 4);

    // Exact key order check on first line.
    let first_keys: Vec<String> = lines[0]
        .split(',')
        .filter_map(|part| part.split('"').nth(1).map(str::to_string))
        .take(8)
        .collect();
    assert_eq!(
        first_keys,
        vec![
            "run", "module", "revision", "started", "ended", "outcome", "verdict", "changed"
        ]
    );

    let r0: Value = serde_json::from_str(lines[0]).unwrap();
    let r1: Value = serde_json::from_str(lines[1]).unwrap();
    let r2: Value = serde_json::from_str(lines[2]).unwrap();
    let r3: Value = serde_json::from_str(lines[3]).unwrap();

    assert_eq!(r0["run"], "c0de0001-5cfa-471b-b570-61810db65c39");
    assert_eq!(r0["outcome"], "ok");
    assert_eq!(r0["verdict"], "applied");
    assert_eq!(r0["changed"], serde_json::json!(["greeting.txt"]));

    assert_eq!(r1["outcome"], "unchanged");
    assert_eq!(r1["verdict"], "unchanged");
    assert_eq!(r1["changed"], serde_json::json!([]));

    assert_eq!(r2["outcome"], "rejected");
    assert_eq!(r2["verdict"], "invalid");
    assert_eq!(r2["module"], "other");

    assert_eq!(r3["run"], "e1e10004-5cfa-471b-b570-61810db65c39");
    assert!(r3["ended"].is_null());
    assert!(r3["outcome"].is_null());
    assert!(r3["verdict"].is_null());
    assert_eq!(r3["changed"], serde_json::json!([]));

    // 2. Filtering: --status, --module, --limit.
    let interrupted = isolated_cmd(tmp.path(), &home)
        .args([
            "log",
            "runs",
            "--log",
            log_file.to_str().unwrap(),
            "--status",
            "interrupted",
        ])
        .output()
        .unwrap();
    assert_eq!(interrupted.status.code(), Some(0));
    assert_eq!(stdout_str(&interrupted).lines().count(), 1);
    assert!(stdout_str(&interrupted).contains("e1e10004"));

    let by_mod = isolated_cmd(tmp.path(), &home)
        .args([
            "log",
            "runs",
            "--log",
            log_file.to_str().unwrap(),
            "--module",
            "other",
        ])
        .output()
        .unwrap();
    assert_eq!(by_mod.status.code(), Some(0));
    assert_eq!(stdout_str(&by_mod).lines().count(), 1);
    assert!(stdout_str(&by_mod).contains("d00d0003"));

    let limited = isolated_cmd(tmp.path(), &home)
        .args([
            "log",
            "runs",
            "--log",
            log_file.to_str().unwrap(),
            "--limit",
            "2",
        ])
        .output()
        .unwrap();
    assert_eq!(limited.status.code(), Some(0));
    let lim_stdout = stdout_str(&limited);
    let lim_lines: Vec<&str> = lim_stdout.lines().collect();
    assert_eq!(lim_lines.len(), 2);
    assert!(lim_lines[0].contains("d00d0003"));
    assert!(lim_lines[1].contains("e1e10004"));

    // 3. `log show` full ID and unique prefix return byte-identical raw lines.
    let show_full = isolated_cmd(tmp.path(), &home)
        .args([
            "log",
            "show",
            "--log",
            log_file.to_str().unwrap(),
            "c0de0002-5cfa-471b-b570-61810db65c39",
        ])
        .output()
        .unwrap();
    assert_eq!(show_full.status.code(), Some(0));
    let expected_c0de0002: String = LOG_FIXTURE
        .lines()
        .filter(|l| l.contains("\"run\":\"c0de0002-5cfa-471b-b570-61810db65c39\""))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(stdout_str(&show_full), expected_c0de0002);

    let show_prefix = isolated_cmd(tmp.path(), &home)
        .args([
            "log",
            "show",
            "--log",
            log_file.to_str().unwrap(),
            "c0de0001",
        ])
        .output()
        .unwrap();
    assert_eq!(show_prefix.status.code(), Some(0));
    assert_eq!(stdout_str(&show_prefix).lines().count(), 4);

    // 4. Unknown and ambiguous prefixes exit 2 with empty stdout.
    let unknown = isolated_cmd(tmp.path(), &home)
        .args(["log", "show", "--log", log_file.to_str().unwrap(), "nope"])
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    assert!(stdout_str(&unknown).is_empty());
    assert!(stderr_str(&unknown).contains("no such run: nope"));

    let ambig = isolated_cmd(tmp.path(), &home)
        .args(["log", "show", "--log", log_file.to_str().unwrap(), "c0de"])
        .output()
        .unwrap();
    assert_eq!(ambig.status.code(), Some(2));
    assert!(stdout_str(&ambig).is_empty());
    assert!(stderr_str(&ambig).contains("ambiguous run: c0de"));

    // 5. Neither command modified the log file.
    assert_eq!(fs::read(&log_file).unwrap(), before);

    // 6. Missing log file never creates parent dir or file.
    let missing_dir = tmp.path().join("does-not-exist");
    let missing_log = missing_dir.join("run.jsonl");
    let miss_runs = isolated_cmd(tmp.path(), &home)
        .args(["log", "runs", "--log", missing_log.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(miss_runs.status.code(), Some(0));
    assert!(stdout_str(&miss_runs).is_empty());
    assert!(!missing_dir.exists());

    let miss_show = isolated_cmd(tmp.path(), &home)
        .args(["log", "show", "--log", missing_log.to_str().unwrap(), "x"])
        .output()
        .unwrap();
    assert_eq!(miss_show.status.code(), Some(2));
    assert!(!missing_dir.exists());

    // 7. Directory path as log fails with exit 2.
    let dir_log = isolated_cmd(tmp.path(), &home)
        .args(["log", "runs", "--log", state.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(dir_log.status.code(), Some(2));
    assert!(stderr_str(&dir_log).contains("cannot read log:"));

    // 8. Default path follows XDG_STATE_HOME, empty XDG_STATE_HOME falls back to ~/.local/state,
    //    and --log beats SKOGAI_LOG.
    let xdg_log = state.join("skogai/run.jsonl");
    fs::create_dir_all(xdg_log.parent().unwrap()).unwrap();
    fs::write(&xdg_log, LOG_FIXTURE).unwrap();
    let via_xdg = isolated_cmd(tmp.path(), &home)
        .env("XDG_STATE_HOME", &state)
        .args(["log", "runs"])
        .output()
        .unwrap();
    assert_eq!(via_xdg.status.code(), Some(0));
    assert_eq!(stdout_str(&via_xdg).lines().count(), 4);

    let fallback_log = home.join(".local/state/skogai/run.jsonl");
    fs::create_dir_all(fallback_log.parent().unwrap()).unwrap();
    fs::write(&fallback_log, LOG_FIXTURE).unwrap();
    let empty_xdg = isolated_cmd(tmp.path(), &home)
        .env("XDG_STATE_HOME", "")
        .args(["log", "runs"])
        .output()
        .unwrap();
    assert_eq!(empty_xdg.status.code(), Some(0));
    assert_eq!(stdout_str(&empty_xdg).lines().count(), 4);

    let empty_file = tmp.path().join("empty.jsonl");
    fs::write(&empty_file, "").unwrap();
    let flag_wins = isolated_cmd(tmp.path(), &home)
        .env("SKOGAI_LOG", &empty_file)
        .args(["log", "runs", "--log", log_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(flag_wins.status.code(), Some(0));
    assert_eq!(stdout_str(&flag_wins).lines().count(), 4);
}

#[cfg(unix)]
#[test]
fn external_command_discovery_precedence_env_injection_and_exit_code() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let hub = tmp.path().join("hub");
    let cmd_dir_1 = tmp.path().join("cmds1");
    let path_bin = tmp.path().join("pathbin");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(hub.join(".skogai")).unwrap();
    fs::create_dir_all(&cmd_dir_1).unwrap();
    fs::create_dir_all(&path_bin).unwrap();

    let mk_script = |dir: &Path, name: &str, body: &str| -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, body).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    };

    // High-precedence `skogai-probe` prints injected env vars & args and exits 42.
    mk_script(
        &cmd_dir_1,
        "skogai-probe",
        "#!/bin/sh\nprintf 'WINNER=cmds1\\nSKOGAI=%s\\nLOCAL=%s\\nCFG=%s\\nSTATE=%s\\nSYS=%s\\nARGS=%s\\n' \"$SKOGAI\" \"$SKOGAI_LOCAL_DIR\" \"$SKOGAI_CONFIG_DIR\" \"$SKOGAI_STATE_DIR\" \"$SKOGAI_SYSTEM_DIR\" \"$*\"\nexit 42\n",
    );
    // Lower-precedence `skogai-probe` in PATH should be shadowed.
    mk_script(
        &path_bin,
        "skogai-probe",
        "#!/bin/sh\necho WINNER=path\nexit 0\n",
    );
    // External attempting to shadow built-in `env` must never win.
    mk_script(
        &cmd_dir_1,
        "skogai-env",
        "#!/bin/sh\necho HIJACKED\nexit 99\n",
    );

    // 1. `skogai commands --json` lists built-ins + active & shadowed externals.
    let list = isolated_cmd(&hub, &home)
        .env("SKOGAI_COMMANDS", &cmd_dir_1)
        .env("PATH", &path_bin)
        .args(["--json", "commands"])
        .output()
        .unwrap();
    assert_eq!(list.status.code(), Some(0), "stderr: {}", stderr_str(&list));
    let val: Value = serde_json::from_str(&stdout_str(&list)).unwrap();
    let cmds = val["commands"].as_array().unwrap();
    assert!(
        cmds.iter()
            .any(|c| c["name"] == "probe" && c["kind"] == "external" && c["shadowed"] == false)
    );
    assert!(
        cmds.iter()
            .any(|c| c["name"] == "probe" && c["kind"] == "external" && c["shadowed"] == true)
    );
    assert!(
        cmds.iter().any(|c| c["name"] == "env"
            && c["kind"] == "external"
            && c["shadowed_by"] == "builtin")
    );

    // 2. Dispatch executes winner, injects unset SKOGAI_* vars, preserves caller-set ones,
    //    forwards flags/args verbatim, and propagates exit code 42.
    let custom_cfg = tmp.path().join("caller-cfg");
    let run = isolated_cmd(&hub, &home)
        .env("SKOGAI_COMMANDS", &cmd_dir_1)
        .env("SKOGAI_CONFIG_DIR", &custom_cfg)
        .env("PATH", &path_bin)
        .args(["probe", "--flag", "arg1"])
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(42));
    let out = stdout_str(&run);
    assert!(out.contains("WINNER=cmds1"), "{out}");
    assert!(out.contains(&format!("SKOGAI={}", hub.display())), "{out}");
    assert!(
        out.contains(&format!("LOCAL={}", hub.join(".skogai").display())),
        "{out}"
    );
    assert!(
        out.contains(&format!("CFG={}", custom_cfg.display())),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "STATE={}",
            home.join(".local/state/skogai").display()
        )),
        "{out}"
    );
    assert!(out.contains("SYS=/etc/skogai"), "{out}");
    assert!(out.contains("ARGS=--flag arg1"), "{out}");

    // 3. Built-in `env` is not hijacked by `skogai-env`.
    let builtin = isolated_cmd(&hub, &home)
        .env("SKOGAI_COMMANDS", &cmd_dir_1)
        .arg("env")
        .output()
        .unwrap();
    assert_eq!(builtin.status.code(), Some(0));
    assert!(!stdout_str(&builtin).contains("HIJACKED"));
}

#[cfg(unix)]
#[test]
fn global_flags_reach_externals_as_env() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempdir().unwrap();
    let script = tmp.path().join("skogai-probe");
    fs::write(
        &script,
        "#!/bin/sh\nprintf '%s,%s,%s,%s,%s' \"${SKOGAI_JSON-unset}\" \"${SKOGAI_QUIET-unset}\" \"${SKOGAI_VERBOSE-unset}\" \"${SKOGAI_COLOR-unset}\" \"${NO_COLOR-unset}\"\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let probe = |env: &[(&str, &str)], flags: &[&str]| {
        let out = isolated_cmd(tmp.path(), tmp.path())
            .env("SKOGAI_COMMANDS", tmp.path())
            .envs(env.iter().copied())
            .args(flags)
            .arg("probe")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
        stdout_str(&out)
    };

    assert_eq!(probe(&[], &[]), "unset,unset,unset,unset,unset");
    assert_eq!(
        probe(&[], &["--json", "-q", "-vv", "--color", "never"]),
        "1,1,2,never,1"
    );
    assert_eq!(
        probe(&[], &["--color", "always"]),
        "unset,unset,unset,always,unset"
    );
    // The same settings from the environment, as a module that calls skogai again passes them.
    assert_eq!(
        probe(
            &[
                ("SKOGAI_JSON", "1"),
                ("SKOGAI_QUIET", "true"),
                ("SKOGAI_VERBOSE", "2"),
                ("SKOGAI_COLOR", "always")
            ],
            &[]
        ),
        "1,1,2,always,unset"
    );
    // Off in any spelling is unset for the module.
    assert_eq!(
        probe(&[("SKOGAI_JSON", "off"), ("SKOGAI_QUIET", "")], &[]),
        "unset,unset,unset,unset,unset"
    );
}

#[test]
fn exit_codes_for_help_version_unknown_and_bad_args() {
    let tmp = tempdir().unwrap();

    let help = isolated_cmd(tmp.path(), tmp.path())
        .arg("--help")
        .output()
        .unwrap();
    assert_eq!(help.status.code(), Some(0));

    let ver = isolated_cmd(tmp.path(), tmp.path())
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(ver.status.code(), Some(0));
    assert!(stdout_str(&ver).contains(concat!("skogai ", env!("CARGO_PKG_VERSION"))));

    let unknown = isolated_cmd(tmp.path(), tmp.path())
        .env("PATH", tmp.path())
        .arg("nonexistent-subcmd")
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    assert!(stderr_str(&unknown).contains("unknown command 'nonexistent-subcmd'"));

    let bad_name = isolated_cmd(tmp.path(), tmp.path())
        .arg("Bad_Name")
        .output()
        .unwrap();
    assert_eq!(bad_name.status.code(), Some(2));
    assert!(stderr_str(&bad_name).contains("invalid command name"));

    let bad_flag = isolated_cmd(tmp.path(), tmp.path())
        .args(["env", "--no-such-flag"])
        .output()
        .unwrap();
    assert_eq!(bad_flag.status.code(), Some(2));
}

// --- mount: external commands describe themselves --------------------------------------

fn examples_commands() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/commands")
}

/// Parse `skogai commands --usage` output the way a mount does: as a spec fragment.
fn parse_mounted(kdl: &str) -> usage::Spec {
    format!("bin skogai\n{kdl}")
        .parse()
        .unwrap_or_else(|e| panic!("mounted output must parse: {e}\n{kdl}"))
}

#[test]
fn usage_spec_mounts_external_commands() {
    let tmp = tempdir().unwrap();
    let out = isolated_cmd(tmp.path(), tmp.path())
        .arg("usage")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let parsed: usage::Spec = stdout_str(&out).parse().unwrap();
    assert_eq!(parsed.cmd.mounts.len(), 1);
    assert_eq!(parsed.cmd.mounts[0].run, "skogai commands --usage");
    assert_eq!(
        parsed.cmd.mounts[0].synopsis.as_deref(),
        Some("[COMMAND] [ARGS]…")
    );
}

#[test]
fn commands_usage_resolves_every_template_source() {
    let tmp = tempdir().unwrap();
    let out = isolated_cmd(tmp.path(), tmp.path())
        .env("SKOGAI_COMMANDS", examples_commands())
        .args(["commands", "--usage"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    let spec = parse_mounted(&stdout_str(&out));
    let cmds = &spec.cmd.subcommands;

    // Sidecar `.usage.kdl`.
    assert!(cmds["greet"].help.as_deref().unwrap().contains("sidecar"));
    assert_eq!(
        cmds["greet"].effect,
        Some(usage::spec::effect::SpecCommandEffect::Read)
    );
    // `#USAGE` header in a `usage bash` script.
    let hello = &cmds["hello"];
    assert!(hello.help.as_deref().unwrap().contains("#USAGE"));
    assert!(hello.flags.iter().any(|f| f.name == "loud"));
    let choices = hello.args[0].choices.as_ref().unwrap();
    assert_eq!(choices.choices, ["world", "skogix", "agent"]);
    // `--usage` exec.
    assert!(cmds["ping"].help.as_deref().unwrap().contains("--usage"));
    assert!(cmds["ping"].flags.iter().any(|f| f.name == "count"));
}

#[cfg(unix)]
#[test]
fn sidecar_wins_and_bad_or_slow_specs_fall_back_to_bare() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempdir().unwrap();
    let dir = tmp.path().join("commands");
    fs::create_dir_all(&dir).unwrap();
    let mk = |name: &str, body: &str| {
        let p = dir.join(name);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    };
    // Sidecar beats `--usage`.
    mk("skogai-both", "echo 'cmd both help=\"exec\"'");
    fs::write(
        dir.join("skogai-both.usage.kdl"),
        "cmd both help=\"sidecar\"\n",
    )
    .unwrap();
    // Claims another name -> rejected, bare.
    mk("skogai-liar", "echo 'cmd doctor help=\"hijack\"'");
    // Fails on --usage -> bare.
    mk("skogai-plain", "exit 1");
    // Hangs on --usage -> killed after the timeout, bare.
    mk("skogai-slow", "sleep 30");
    // Its child is killed with it, not left running.
    let orphan = tmp.path().join("orphan.pid");
    mk(
        "skogai-slow2",
        &format!("sleep 30 &\necho $! > '{}'\nwait", orphan.display()),
    );
    mk("skogai-slow3", "sleep 30");
    // Shadowed by a built-in -> not emitted at all.
    mk("skogai-env", "echo 'cmd env'");

    let started = std::time::Instant::now();
    let out = isolated_cmd(tmp.path(), tmp.path())
        .env("SKOGAI_COMMANDS", &dir)
        .args(["commands", "--usage"])
        .output()
        .unwrap();
    // Three timeouts of 2s, waited for together.
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    let pid = fs::read_to_string(&orphan).unwrap();
    let gone = (0..100).any(|_| {
        // A killed process nobody has reaped yet still answers `kill -0`; its state is Z.
        let ps = Command::new("ps")
            .args(["-o", "stat=", "-p", pid.trim()])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&ps.stdout).trim().to_string();
        let gone = state.is_empty() || state.starts_with('Z');
        if !gone {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        gone
    });
    assert!(gone, "the timeout left the extension's child running");
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    let spec = parse_mounted(&stdout_str(&out));
    let cmds = &spec.cmd.subcommands;

    assert_eq!(cmds["both"].help.as_deref(), Some("sidecar"));
    for bare in ["liar", "plain", "slow"] {
        assert_eq!(
            cmds[bare].help.as_deref(),
            Some("External command (no usage spec)"),
            "{bare} should fall back to bare"
        );
        assert!(cmds[bare].args[0].var, "{bare} passes arguments through");
    }
    assert!(!cmds.contains_key("doctor"));
    assert!(!cmds.contains_key("env"));
}

/// End-to-end: the real `usage` CLI resolves the mount by running `skogai` from PATH.
#[test]
fn usage_cli_completes_mounted_external_commands() {
    let Ok(probe) = Command::new("usage").arg("--version").output() else {
        eprintln!("skipping: `usage` CLI not on PATH");
        return;
    };
    if !probe.status.success() {
        return;
    }
    let tmp = tempdir().unwrap();
    let spec_out = isolated_cmd(tmp.path(), tmp.path())
        .arg("usage")
        .output()
        .unwrap();
    let spec_file = tmp.path().join("skogai.usage.kdl");
    fs::write(&spec_file, &spec_out.stdout).unwrap();

    let bin_dir = Path::new(bin()).parent().unwrap();
    let mut paths = vec![bin_dir.to_path_buf()];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let path = std::env::join_paths(paths).unwrap();

    let complete = |words: &[&str]| -> Vec<String> {
        let out = Command::new("usage")
            .arg("complete-word")
            .arg("--file")
            .arg(&spec_file)
            .arg("--")
            .args(words)
            .env("PATH", &path)
            .env("SKOGAI_COMMANDS", examples_commands())
            .env("HOME", tmp.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", stderr_str(&out));
        stdout_str(&out).lines().map(str::to_string).collect()
    };

    let top = complete(&["skogai", ""]);
    for name in ["doctor", "greet", "hello", "ping"] {
        assert!(top.iter().any(|w| w == name), "missing {name} in {top:?}");
    }
    assert_eq!(
        complete(&["skogai", "hello", ""]),
        ["world", "skogix", "agent"]
    );
    assert!(
        complete(&["skogai", "ping", "-"])
            .iter()
            .any(|w| w == "--count")
    );

    // Values that come from this machine, through `skogai __complete`.
    let log = tmp.path().join("run.jsonl");
    fs::write(&log, LOG_FIXTURE).unwrap();
    let log = log.to_str().unwrap();
    let has = |words: &[&str], want: &str| {
        let got = complete(words);
        assert!(
            got.iter().any(|w| w.starts_with(want)),
            "{words:?}: {got:?}"
        );
    };
    has(&["skogai", "log", "--log", log, "show", "e1"], "e1e10004-");
    has(
        &["skogai", "log", "--log", log, "runs", "--module", ""],
        "other",
    );
    has(
        &["skogai", "log", "--log", log, "runs", "--status", ""],
        "rejected",
    );
    has(&["skogai", "help", "g"], "greet");

    // `--log` is global, but usage looks for a completer on the command being typed only.
    fs::write(tmp.path().join("notes.txt"), "").unwrap();
    let dir = format!("{}/", tmp.path().display());
    for sub in ["runs", "show"] {
        let got = complete(&["skogai", "log", sub, "--log", &dir]);
        assert!(got.iter().any(|w| w.ends_with("run.jsonl")), "{got:?}");
        assert!(!got.iter().any(|w| w.ends_with("notes.txt")), "{got:?}");
    }
    // Nothing to offer, which must not turn into a list of file names.
    let limits = complete(&["skogai", "log", "runs", "--limit", ""]);
    assert!(limits.is_empty(), "{limits:?}");
}

/// Every extension spec in this repo is used, and lints clean together with the built-ins.
#[test]
fn shipped_extension_specs_are_valid() {
    let tmp = tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dirs = [examples_commands(), root.join(".skogai/commands")];
    let run = |args: &[&str]| {
        let out = isolated_cmd(tmp.path(), tmp.path())
            .env("SKOGAI_COMMANDS", std::env::join_paths(&dirs).unwrap())
            .env("PATH", tmp.path())
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
        stdout_str(&out)
    };

    let report: Value = serde_json::from_str(&run(&["commands", "--json"])).unwrap();
    let entry = |name: &str| {
        let all = report["commands"].as_array().unwrap();
        all.iter().find(|c| c["name"] == name).unwrap().clone()
    };
    assert_eq!(entry("greet")["spec"], "sidecar");
    assert_eq!(entry("hello")["spec"], "script");
    assert_eq!(entry("demo")["spec"], "sidecar");
    assert_eq!(entry("greet")["effect"], "read");
    // Plain `doctor` reads; `--fix` raises the worst it can do.
    assert_eq!(entry("doctor")["effect"], "write");
    assert_eq!(entry("env")["effect"], "read");
    assert_eq!(entry("events")["effect"], "write");
    // Unknown is left out, never reported as safe.
    assert!(entry("hello").get("effect").is_none());

    let all = run(&["usage", "--all"]);
    let spec: usage::Spec = all.parse().unwrap();
    assert!(spec.cmd.mounts.is_empty(), "--all leaves no mount to run");
    assert!(
        spec.cmd.subcommands["events"]
            .subcommands
            .contains_key("publish")
    );

    if Command::new("usage").arg("--version").output().is_ok() {
        let file = tmp.path().join("all.usage.kdl");
        fs::write(&file, &all).unwrap();
        let lint = Command::new("usage")
            .args(["lint", "--warnings-as-errors"])
            .arg(&file)
            .output()
            .unwrap();
        assert!(lint.status.success(), "{}", stdout_str(&lint));
    }
}

#[cfg(unix)]
#[test]
fn an_extensions_own_mounts_show_in_help_and_usage_all() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempdir().unwrap();
    let dir = tmp.path().join("commands");
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("skogai-big");
    fs::write(&exe, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    // A mount, one inside its output, and one that fails: that one mounts nothing.
    let part = tmp.path().join("part.kdl");
    fs::write(
        &part,
        "cmd view help=\"See one\" { mount run=\"echo 'cmd deep help=Deeper'\"; }\n",
    )
    .unwrap();
    let sidecar = format!(
        "cmd big help=\"Big\" {{\n cmd repo help=\"Repos\" {{ mount run=\"cat '{}'\"; }}\n cmd gone help=\"Gone\" {{ mount run=\"exit 3\"; }}\n}}\n",
        part.display()
    );
    fs::write(dir.join("skogai-big.usage.kdl"), sidecar).unwrap();
    let run = |args: &[&str]| {
        let out = isolated_cmd(tmp.path(), tmp.path())
            .env("SKOGAI_COMMANDS", &dir)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
        stdout_str(&out)
    };
    assert!(run(&["help", "big"]).contains("Repos"));
    assert!(run(&["help", "big", "repo"]).contains("See one"));
    assert!(run(&["help", "big", "repo", "view"]).contains("Deeper"));
    let all: usage::Spec = run(&["usage", "--all"]).parse().unwrap();
    let repo = &all.cmd.subcommands["big"].subcommands["repo"];
    assert!(repo.mounts.is_empty() && repo.subcommands.contains_key("view"));
}

#[test]
fn help_covers_builtins_and_externals() {
    let tmp = tempdir().unwrap();
    let help = |args: &[&str]| {
        isolated_cmd(tmp.path(), tmp.path())
            .env("SKOGAI_COMMANDS", examples_commands())
            .arg("help")
            .args(args)
            .output()
            .unwrap()
    };
    let builtin = help(&["log", "runs"]);
    assert_eq!(builtin.status.code(), Some(0));
    assert!(stdout_str(&builtin).contains("Usage: skogai log runs"));

    let external = help(&["greet"]);
    assert_eq!(external.status.code(), Some(0), "{}", stderr_str(&external));
    let page = stdout_str(&external);
    assert!(page.contains("Usage: skogai greet <name>"), "{page}");
    assert!(page.contains("skogai greet agent"), "{page}");

    assert!(stdout_str(&help(&[])).contains("Usage: skogai"));
    for unknown in [["nope", ""], ["log", "nope"], ["greet", "nope"]] {
        let out = help(&unknown);
        assert_eq!(out.status.code(), Some(2), "{unknown:?}");
        assert!(out.stdout.is_empty());
        assert!(stderr_str(&out).contains("no such command"));
    }
}

#[cfg(unix)]
#[test]
fn doctor_names_a_broken_extension_spec() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempdir().unwrap();
    let (real, linked) = (tmp.path().join("real"), tmp.path().join("linked"));
    fs::create_dir_all(&real).unwrap();
    fs::create_dir_all(&linked).unwrap();
    let exe = real.join("skogai-thing");
    fs::write(&exe, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    // Only the executable is linked; its spec is found beside the real file.
    std::os::unix::fs::symlink(&exe, linked.join("skogai-thing")).unwrap();

    let check = |kdl: &str| {
        fs::write(real.join("skogai-thing.usage.kdl"), kdl).unwrap();
        let out = isolated_cmd(tmp.path(), tmp.path())
            .env("SKOGAI_COMMANDS", &linked)
            .env("PATH", tmp.path())
            .args(["doctor", "--json"])
            .output()
            .unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        let checks = report["checks"].as_array().unwrap();
        checks
            .iter()
            .find(|c| c["name"] == "command_specs")
            .unwrap()
            .clone()
    };
    assert_eq!(check("cmd thing effect=read")["status"], "ok");
    // `\\$` is the shell's escape, not KDL's.
    let broken = check("cmd thing help=\"\\$HOME\"");
    assert_eq!(broken["status"], "warn");
    let detail = broken["detail"].as_str().unwrap();
    assert!(detail.contains("skogai-thing.usage.kdl"), "{detail}");
    let hijack = check("cmd doctor");
    assert!(hijack["detail"].as_str().unwrap().contains("cmd thing"));
}

/// The crate that stands in for the oldest supported usage really is that version.
#[test]
fn spec_floor_matches_min_usage_version() {
    let manifest = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spec-floor/Cargo.toml"),
    )
    .unwrap();
    let min = skogai::cli::spec::MIN_USAGE_VERSION;
    assert!(manifest.contains(&format!("usage-lib = {{ version = \"={min}\"")));
}

#[cfg(unix)]
#[test]
fn doctor_mise_checks_use_hub_config() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let hub = tmp.path().join("hub");
    let bin_dir = tmp.path().join("bin");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(hub.join(".skogai/config")).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();
    let hub_config = hub.join(".skogai/config/mise.toml");
    fs::write(
        &hub_config,
        "min_version = \"2026.10.4\"\n[tools]\nfnox = \"latest\"\n",
    )
    .unwrap();
    let envd = home.join(".config/environment.d");
    fs::create_dir_all(&envd).unwrap();
    fs::write(
        envd.join("50-skogai-mise.conf"),
        "MISE_DEFAULT_CONFIG_FILENAME=.skogai/config/mise.toml\n",
    )
    .unwrap();
    fs::write(hub.join("fnox.toml"), "").unwrap();
    let age_key = home.join(".config/fnox/age.txt");
    fs::create_dir_all(age_key.parent().unwrap()).unwrap();
    fs::write(&age_key, "AGE-SECRET-KEY-1FAKE\n").unwrap();
    fs::set_permissions(&age_key, fs::Permissions::from_mode(0o600)).unwrap();

    // Fake mise: version and outputs come from env so each case can vary them.
    let fake = bin_dir.join("mise");
    fs::write(
        &fake,
        format!(
            r#"#!/bin/sh
case "$1 $2" in
  "--version "*) echo "$FAKE_MISE_VERSION linux-x64 (2026-10-20)" ;;
  "config ls") if [ -n "$FAKE_MISE_LOADED" ]; then echo '[{{"path":"{cfg}","tools":["fnox"]}}]'; else echo '[]'; fi ;;
  "ls --current") echo '{{"fnox":[{{"version":"1.2.0","installed":'"$FAKE_MISE_INSTALLED"'}}],"packslip:github.com/skogai/cli":[{{"version":"0.1.0","installed":true,"install_path":"/nonexistent/skogai"}}]}}' ;;
  "exec --") [ "$3 $4" = "fnox check" ] || exit 1; echo "TOKEN=leaked-secret-value"; echo "leaked-secret-value" >&2; exit "$FAKE_MISE_SECRETS_EXIT" ;;
  "completion zsh") [ "$3 $4" = "--tool skogai" ] && echo '#compdef skogai' ;;
  *) echo "unexpected: $*" >&2; exit 1 ;;
esac
"#,
            cfg = hub_config.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin_dir.clone()).chain(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        )),
    )
    .unwrap();

    let run = |vars: &[(&str, &str)]| -> (Option<i32>, Value) {
        let mut cmd = isolated_cmd(&hub, &home);
        cmd.env("SKOGAI", &hub)
            .env("PATH", &path)
            .env("MISE_DEFAULT_CONFIG_FILENAME", ".skogai/config/mise.toml")
            .env("FAKE_MISE_VERSION", "2026.10.4")
            .env("FAKE_MISE_LOADED", "1")
            .env("FAKE_MISE_INSTALLED", "true")
            .env("FAKE_MISE_SECRETS_EXIT", "0")
            .env("MISE_SHELL", "zsh");
        for (k, v) in vars {
            cmd.env(k, v);
        }
        let out = cmd.args(["--json", "doctor", "--strict"]).output().unwrap();
        assert!(
            !stdout_str(&out).contains("leaked-secret-value")
                && !stderr_str(&out).contains("leaked-secret-value"),
            "doctor leaked a secret"
        );
        (
            out.status.code(),
            serde_json::from_str(&stdout_str(&out)).unwrap(),
        )
    };
    let status_of = |report: &Value, name: &str| -> String {
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap_or_else(|| panic!("no {name} check in {report}"))["status"]
            .as_str()
            .unwrap()
            .to_string()
    };

    let (code, report) = run(&[]);
    assert_eq!(code, Some(0), "{report}");
    for name in [
        "mise_config_env",
        "mise_config_loaded",
        "mise_version",
        "mise_tools",
        "skogai_version",
        "fnox_age_key",
        "fnox_secrets",
        "mise_activated",
        "skogai_completions",
    ] {
        assert_eq!(status_of(&report, name), "ok", "{name}: {report}");
    }

    let (code, report) = run(&[("MISE_DEFAULT_CONFIG_FILENAME", "")]);
    assert_eq!(code, Some(3));
    assert_eq!(status_of(&report, "mise_config_env"), "fail");

    let (code, report) = run(&[("FAKE_MISE_LOADED", "")]);
    assert_eq!(code, Some(3));
    assert_eq!(status_of(&report, "mise_config_loaded"), "fail");
    assert_eq!(status_of(&report, "mise_tools"), "warn");

    let (code, report) = run(&[("FAKE_MISE_VERSION", "2026.9.1")]);
    assert_eq!(code, Some(3));
    assert_eq!(status_of(&report, "mise_version"), "fail");

    let (code, report) = run(&[("FAKE_MISE_INSTALLED", "false")]);
    assert_eq!(code, Some(3));
    assert_eq!(status_of(&report, "mise_tools"), "fail");

    let (code, report) = run(&[("FAKE_MISE_SECRETS_EXIT", "1")]);
    // Must stay silent about what fnox printed.
    assert_eq!(code, Some(3));
    assert_eq!(status_of(&report, "fnox_secrets"), "fail");

    // Claude Code: the SessionStart hook's `mise hook-env` counts as activation.
    let (code, report) = run(&[("MISE_SHELL", ""), ("CLAUDECODE", "1")]);
    assert_eq!(code, Some(3));
    assert_eq!(status_of(&report, "mise_activated"), "fail");
    let (code, report) = run(&[
        ("MISE_SHELL", ""),
        ("CLAUDECODE", "1"),
        ("__MISE_SESSION", "x"),
    ]);
    assert_eq!(code, Some(0), "{report}");

    let (code, report) = run(&[("MISE_SHELL", "bash")]);
    assert_eq!(code, Some(3));
    assert_eq!(status_of(&report, "skogai_completions"), "fail");

    fs::set_permissions(&age_key, fs::Permissions::from_mode(0o644)).unwrap();
    let (code, report) = run(&[]);
    assert_eq!(code, Some(3));
    assert_eq!(status_of(&report, "fnox_age_key"), "fail");
    assert_eq!(status_of(&report, "fnox_secrets"), "warn");

    // --fix makes the key private and checks again, which unblocks fnox_secrets.
    let fix = |vars: &[(&str, &str)]| -> (Option<i32>, Value) {
        let mut cmd = isolated_cmd(&hub, &home);
        cmd.env("SKOGAI", &hub)
            .env("PATH", &path)
            .env("MISE_DEFAULT_CONFIG_FILENAME", ".skogai/config/mise.toml")
            .env("FAKE_MISE_VERSION", "2026.10.4")
            .env("FAKE_MISE_LOADED", "1")
            .env("FAKE_MISE_INSTALLED", "true")
            .env("FAKE_MISE_SECRETS_EXIT", "0")
            .env("MISE_SHELL", "zsh")
            .envs(vars.iter().copied());
        let out = cmd.args(["--json", "doctor", "--fix"]).output().unwrap();
        assert!(!stdout_str(&out).contains("leaked-secret-value"));
        assert!(!stderr_str(&out).contains("leaked-secret-value"));
        let report = serde_json::from_str(&stdout_str(&out)).unwrap();
        (out.status.code(), report)
    };
    // By name: a machine without fnox or usage has entries for those first.
    let fix_status = |report: &Value, check: &str| -> String {
        let fixes = report["fixes"].as_array().unwrap();
        let fix = fixes.iter().find(|f| f["check"] == check);
        let fix = fix.unwrap_or_else(|| panic!("no {check} fix in {report}"));
        fix["status"].as_str().unwrap().to_string()
    };
    let (code, report) = fix(&[]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(fix_status(&report, "fnox_age_key"), "fixed");
    assert_eq!(status_of(&report, "fnox_age_key"), "ok");
    assert_eq!(status_of(&report, "fnox_secrets"), "ok");
    let mode = fs::metadata(&age_key).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);

    // The fake mise refuses `install`: a fix that fails exits 4 and says so.
    let (code, report) = fix(&[("FAKE_MISE_INSTALLED", "false")]);
    assert_eq!(code, Some(4), "{report}");
    assert_eq!(fix_status(&report, "mise_tools"), "failed");
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .args(["-c", "protocol.file.allow=always"])
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", stderr_str(&out));
}

#[test]
fn doctor_fails_on_uninitialised_submodule() {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let dep = tmp.path().join("dep");
    let hub = tmp.path().join("hub");
    for d in [&home, &dep, &hub.join(".skogai")] {
        fs::create_dir_all(d).unwrap();
    }
    git(&dep, &["init", "-q"]);
    git(&dep, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&hub, &["init", "-q"]);
    git(
        &hub,
        &["submodule", "add", "-q", dep.to_str().unwrap(), "src/dep"],
    );
    git(&hub, &["commit", "-q", "-m", "add dep"]);

    let run = |strict: bool| {
        let mut cmd = isolated_cmd(&hub, &home);
        cmd.env("SKOGAI", &hub).args(["--json", "doctor"]);
        if strict {
            cmd.arg("--strict");
        }
        let out = cmd.output().unwrap();
        let report: Value = serde_json::from_str(&stdout_str(&out)).unwrap();
        let check = report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "submodules")
            .cloned()
            .unwrap();
        (out.status.code(), check)
    };

    let (code, check) = run(true);
    assert_eq!(code, Some(0), "{check}");
    assert_eq!(check["status"], "ok");

    git(&hub, &["submodule", "deinit", "-q", "-f", "src/dep"]);
    let (code, check) = run(true);
    assert_eq!(code, Some(3), "{check}");
    assert_eq!(check["status"], "fail");
    assert!(
        check["detail"].as_str().unwrap().contains("src/dep"),
        "{check}"
    );

    let fix = |args: &[&str]| {
        let out = isolated_cmd(&hub, &home)
            .env("SKOGAI", &hub)
            // The fixture's submodule is a local path, which git refuses by default.
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "protocol.file.allow")
            .env("GIT_CONFIG_VALUE_0", "always")
            .args(["--json", "doctor", "--fix"])
            .args(args)
            .output()
            .unwrap();
        let report: Value = serde_json::from_str(&stdout_str(&out)).unwrap();
        let fix = report["fixes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["check"] == "submodules")
            .cloned();
        (out.status.code(), fix)
    };
    let (code, planned) = fix(&["--dry-run"]);
    assert_eq!(
        (code, &planned.unwrap()["status"]),
        (Some(0), &"planned".into())
    );
    assert_eq!(run(true).0, Some(3), "a dry run changes nothing");
    let (code, fixed) = fix(&[]);
    assert_eq!(
        (code, &fixed.unwrap()["status"]),
        (Some(0), &"fixed".into())
    );
    assert_eq!(run(true).0, Some(0));
    assert_eq!(fix(&[]).1, None, "nothing left to fix");
}

#[test]
fn plugin_path_prints_one_absolute_directory() {
    let tmp = tempdir().unwrap();
    let out = isolated_cmd(tmp.path(), tmp.path())
        .args(["plugin", "path", "skogai-events"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    let stdout = stdout_str(&out);
    assert_eq!(stdout.lines().count(), 1);
    let dir = Path::new(stdout.trim_end());
    assert!(dir.is_absolute());
    assert!(dir.join(".claude-plugin/plugin.json").is_file());

    let out = isolated_cmd(tmp.path(), tmp.path())
        .args(["plugin", "path", "nope"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(stderr_str(&out).contains("skogai-events"));
}

/// The marketplace names plugins, and this binary has to find each one.
#[test]
fn marketplace_commands_resolve() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(root.join(".claude-plugin/marketplace.json")).unwrap();
    let marketplace: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(marketplace["name"], "skogai");
    for plugin in marketplace["plugins"].as_array().unwrap() {
        let name = plugin["name"].as_str().unwrap();
        let command = plugin["source"]["command"].as_str().unwrap();
        assert_eq!(command, format!("skogai plugin path {name}"));
        let out = isolated_cmd(root, root)
            .args(command.split(' ').skip(1))
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{command}");
    }
}

#[test]
fn env_and_doctor_show_agent_and_repo() {
    let tmp = tempdir().unwrap();
    let repo = tmp.path().join("Checkout");
    fs::create_dir_all(repo.join("src")).unwrap();
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success());
    };
    let value = |sub: &str, list: &str, key: &str, agent: Option<&str>| {
        let mut cmd = isolated_cmd(&repo.join("src"), tmp.path());
        if let Some(agent) = agent {
            cmd.env("SKOGAI_AGENT", agent);
        }
        let out = cmd.args([sub, "--json"]).output().unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        report[list]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["key"] == key || e["name"] == key)
            .unwrap()
            .clone()
    };

    git(&["init", "-q"]);
    // Without a remote, the directory name.
    assert_eq!(value("env", "entries", "repo", None)["value"], "checkout");
    git(&[
        "remote",
        "add",
        "origin",
        "git@github.com:skogai/AgentMail.git",
    ]);
    let agent = Some("skogix");
    assert_eq!(
        value("env", "entries", "SKOGAI_AGENT", agent)["value"],
        "skogix"
    );
    assert_eq!(value("env", "entries", "repo", agent)["value"], "agentmail");
    assert_eq!(
        value("doctor", "checks", "agent", agent)["detail"],
        "skogix"
    );
    assert_eq!(
        value("doctor", "checks", "repo", agent)["detail"],
        "agentmail"
    );

    let unset = value("doctor", "checks", "agent", None);
    assert_eq!(unset["status"], "warn");
    assert_eq!(unset["required"], false);
}

#[cfg(unix)]
#[test]
fn smallhours_forwards_arguments_streams_and_exit_code() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempdir().unwrap();
    let executable = tmp.path().join("smallhours");
    fs::write(
        &executable,
        "#!/bin/sh\nprintf '<%s>\\n' \"$@\"\nprintf 'smallhours stderr\\n' >&2\nexit 17\n",
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();

    let out = isolated_cmd(tmp.path(), tmp.path())
        .env("PATH", tmp.path())
        .args([
            "smallhours",
            "--help",
            "quiz",
            "push",
            "my quiz.csv",
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(17));
    assert_eq!(
        stdout_str(&out),
        "<--help>\n<quiz>\n<push>\n<my quiz.csv>\n<--dry-run>\n"
    );
    assert_eq!(stderr_str(&out), "smallhours stderr\n");
}

#[cfg(unix)]
fn update_fixture(tmp: &Path) -> (PathBuf, PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;

    let bin = tmp.join("bin");
    let commands = tmp.join("commands");
    let hub = tmp.join("hub");
    for dir in [&bin, &commands, &hub.join(".skogai/config")] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(hub.join(".skogai/config/mise.toml"), "").unwrap();
    let scripts = [
        (
            bin.join("mise"),
            "#!/bin/sh\necho \"mise ${PWD##*/} <$MISE_FETCH_REMOTE_VERSIONS_CACHE> $*\" >> \"$LOG\"\n[ \"$1\" = install ] && exit \"${MISE_INSTALL_RC:-0}\"\nexit 0\n",
        ),
        (
            commands.join("skogai-demo"),
            "#!/bin/sh\necho \"demo $* hub=$SKOGAI\" >> \"$LOG\"\n",
        ),
        (
            commands.join("skogai-plain"),
            "#!/bin/sh\necho \"plain $*\" >> \"$LOG\"\n",
        ),
    ];
    for (path, body) in scripts {
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::write(
        commands.join("skogai-demo.usage.kdl"),
        "cmd demo {\n    cmd install effect=write\n}\n",
    )
    .unwrap();
    fs::write(
        commands.join("skogai-plain.usage.kdl"),
        "cmd plain {\n    cmd check effect=read\n}\n",
    )
    .unwrap();
    (bin, commands, hub)
}

#[cfg(unix)]
#[test]
fn update_runs_self_hub_and_module_installs_in_order() {
    let tmp = tempdir().unwrap();
    let (bin, commands, hub) = update_fixture(tmp.path());
    let log = tmp.path().join("log");

    let out = isolated_cmd(tmp.path(), tmp.path())
        .env("PATH", &bin)
        .env("LOG", &log)
        .env("SKOGAI", &hub)
        .env("SKOGAI_COMMANDS", &commands)
        .args(["update"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let hub_name = hub.display();
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!(
            "mise {} <0> use --global --minimum-release-age 0s packslip:github.com/skogai/cli@latest\n\
             mise hub <> install\n\
             demo install hub={hub_name}\n",
            tmp.path().file_name().unwrap().to_str().unwrap()
        )
    );
    let err = stderr_str(&out);
    assert!(err.contains("# skogai demo install"), "{err}");
    assert!(
        !err.contains("plain"),
        "a command without install is skipped: {err}"
    );
}

#[cfg(unix)]
#[test]
fn update_stops_at_the_first_failing_step() {
    let tmp = tempdir().unwrap();
    let (bin, commands, hub) = update_fixture(tmp.path());
    let log = tmp.path().join("log");

    let out = isolated_cmd(tmp.path(), tmp.path())
        .env("PATH", &bin)
        .env("LOG", &log)
        .env("MISE_INSTALL_RC", "7")
        .env("SKOGAI", &hub)
        .env("SKOGAI_COMMANDS", &commands)
        .args(["update"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(7));
    assert!(!fs::read_to_string(&log).unwrap().contains("demo"));
}

#[cfg(unix)]
#[test]
fn update_dry_run_lists_steps_and_runs_nothing() {
    let tmp = tempdir().unwrap();
    let (bin, commands, hub) = update_fixture(tmp.path());
    let log = tmp.path().join("log");

    let out = isolated_cmd(tmp.path(), tmp.path())
        .env("PATH", &bin)
        .env("LOG", &log)
        .env("SKOGAI", &hub)
        .env("SKOGAI_COMMANDS", &commands)
        .args(["update", "--dry-run", "1.2.3"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(!log.exists());
    let err = stderr_str(&out);
    assert!(
        err.contains("packslip:github.com/skogai/cli@1.2.3"),
        "{err}"
    );
    assert!(err.contains("install\n# skogai demo install"), "{err}");
}

/// Runs git for a test, without the developer's own git config.
#[cfg(unix)]
fn git_in(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", stderr_str(&out));
}

/// A hub cloned from an origin whose newest commit, not pulled yet, adds the module `fresh`.
/// Returns the stub bin folder and the hub.
#[cfg(unix)]
fn stale_hub(tmp: &Path) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;

    let (bin, _, origin) = update_fixture(tmp);
    git_in(&origin, &["init", "-q", "-b", "master"]);
    git_in(&origin, &["add", "."]);
    git_in(&origin, &["commit", "-q", "-m", "one"]);
    git_in(tmp, &["clone", "-q", "hub", "clone"]);

    let commands = origin.join("config/commands");
    fs::create_dir_all(&commands).unwrap();
    let fresh = commands.join("skogai-fresh");
    fs::write(&fresh, "#!/bin/sh\necho \"fresh $*\" >> \"$LOG\"\n").unwrap();
    fs::set_permissions(&fresh, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        commands.join("skogai-fresh.usage.kdl"),
        "cmd fresh {\n    cmd install effect=write\n}\n",
    )
    .unwrap();
    git_in(&origin, &["add", "."]);
    git_in(&origin, &["commit", "-q", "-m", "two"]);
    (bin, tmp.join("clone"))
}

#[cfg(unix)]
fn update_in_hub(tmp: &Path, bin: &Path, hub: &Path) -> Output {
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    isolated_cmd(tmp, tmp)
        .env("PATH", path)
        .env("LOG", tmp.join("log"))
        .env("SKOGAI", hub)
        .env("SKOGAI_COMMANDS", hub.join("config/commands"))
        .args(["update"])
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn update_pulls_the_hub_and_installs_a_module_the_pull_added() {
    let tmp = tempdir().unwrap();
    let (bin, hub) = stale_hub(tmp.path());

    let out = update_in_hub(tmp.path(), &bin, &hub);
    let err = stderr_str(&out);
    assert_eq!(out.status.code(), Some(0), "{err}");
    assert!(err.contains("pull --ff-only --no-rebase"), "{err}");
    let log = fs::read_to_string(tmp.path().join("log")).unwrap();
    assert!(log.contains("fresh install"), "{log}");
}

#[cfg(unix)]
#[test]
fn update_stops_when_the_hub_has_diverged() {
    let tmp = tempdir().unwrap();
    let (bin, hub) = stale_hub(tmp.path());
    git_in(&hub, &["commit", "-q", "--allow-empty", "-m", "local"]);

    let out = update_in_hub(tmp.path(), &bin, &hub);
    assert_ne!(out.status.code(), Some(0));
    assert!(!hub.join("config").exists(), "nothing is merged");
    let log = fs::read_to_string(tmp.path().join("log")).unwrap();
    assert!(!log.contains(" install"), "no later step runs: {log}");
}
