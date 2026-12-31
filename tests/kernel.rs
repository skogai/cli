//! Integration tests for Phase 1 Rust kernel groundwork:
//! - Named layers (`env`, `local`, `config`, `system`, `path`, `shipped`)
//! - Dual module discovery (single-file + sibling dir, folder `skogai-<name>` / `argc.sh`)
//! - `SKOGAI_MODULE`, `SKOGAI_MODULE_DIR`, and `SKOGAI_LIB` injection
//! - Layered `skogai.env` precedence + strict security allowlist
//! - Live cached `argc -> KDL` resolution, cache hits, mtime invalidation, and fallbacks
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use tempfile::tempdir;

const NOTES_EXPORT: &str = include_str!("fixtures/notes.export.json");

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_skogai")
}

fn isolated_cmd(exe: &Path, cwd: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(exe);
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        if name.starts_with("SKOGAI") || name.starts_with("XDG_") {
            cmd.env_remove(&key);
        }
    }
    cmd.current_dir(cwd)
        .env("HOME", home)
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env_remove("NO_COLOR");
    cmd
}

fn write_exec(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn stdout_str(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("stdout utf-8")
}

fn stderr_str(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).expect("stderr utf-8")
}

#[test]
fn shipped_layer_and_skogai_lib_injection() {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let install = tmp.path().join("install");
    let local = tmp.path().join("local");
    let sys = tmp.path().join("sys");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&install).unwrap();
    fs::create_dir_all(&local).unwrap();
    fs::create_dir_all(&sys).unwrap();

    // Copy the compiled skogai binary into an isolated install directory with `lib/` and `modules/` beside it.
    let exe = install.join("skogai");
    fs::copy(bin(), &exe).unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();

    let shipped_lib = install.join("lib");
    fs::create_dir_all(&shipped_lib).unwrap();
    fs::write(shipped_lib.join("module.sh"), "# marker\n").unwrap();

    let shipped_modules = install.join("modules");
    let probe_body = "#!/bin/sh\nprintf 'FROM=%s\\nMOD=%s\\nDIR=%s\\nLIB=%s\\n' \"$1\" \"$SKOGAI_MODULE\" \"$SKOGAI_MODULE_DIR\" \"$SKOGAI_LIB\"\n";
    write_exec(&shipped_modules.join("skogai-shipmod"), probe_body);
    write_exec(
        &shipped_modules.join("shipfolder/argc.sh"),
        "#!/bin/sh\nprintf 'FROM=shipfolder\\nMOD=%s\\nDIR=%s\\nLIB=%s\\n' \"$SKOGAI_MODULE\" \"$SKOGAI_MODULE_DIR\" \"$SKOGAI_LIB\"\n",
    );

    // 1. Both shipped modules appear with layer == "shipped".
    let list = isolated_cmd(&exe, tmp.path(), &home)
        .env("SKOGAI_LOCAL_DIR", &local)
        .env("SKOGAI_SYSTEM_DIR", &sys)
        .env("PATH", "/usr/bin:/bin")
        .args(["--json", "commands"])
        .output()
        .unwrap();
    assert_eq!(list.status.code(), Some(0), "{}", stderr_str(&list));
    let report: Value = serde_json::from_str(&stdout_str(&list)).unwrap();
    let cmds = report["commands"].as_array().unwrap();
    let shipmod = cmds
        .iter()
        .find(|c| c["name"] == "shipmod" && c["shadowed"] == false)
        .unwrap();
    assert_eq!(shipmod["layer"], "shipped");
    let shipfolder = cmds
        .iter()
        .find(|c| c["name"] == "shipfolder" && c["shadowed"] == false)
        .unwrap();
    assert_eq!(shipfolder["layer"], "shipped");

    // 2. Dispatching shipped modules injects SKOGAI_MODULE, SKOGAI_MODULE_DIR, and SKOGAI_LIB,
    //    and overwrites any parent module's SKOGAI_MODULE / SKOGAI_MODULE_DIR.
    let run_file = isolated_cmd(&exe, tmp.path(), &home)
        .env("SKOGAI_LOCAL_DIR", &local)
        .env("SKOGAI_SYSTEM_DIR", &sys)
        .env("SKOGAI_MODULE", "parent-mod")
        .env("SKOGAI_MODULE_DIR", "/stale/parent")
        .env("PATH", "/usr/bin:/bin")
        .args(["shipmod", "shipped"])
        .output()
        .unwrap();
    assert_eq!(run_file.status.code(), Some(0), "{}", stderr_str(&run_file));
    let out = stdout_str(&run_file);
    assert!(out.contains("MOD=shipmod\n"), "{out}");
    assert!(
        out.contains(&format!("DIR={}\n", shipped_modules.display())),
        "{out}"
    );
    assert!(
        out.contains(&format!("LIB={}\n", shipped_lib.display())),
        "{out}"
    );

    let run_folder = isolated_cmd(&exe, tmp.path(), &home)
        .env("SKOGAI_LOCAL_DIR", &local)
        .env("SKOGAI_SYSTEM_DIR", &sys)
        .env("PATH", "/usr/bin:/bin")
        .args(["shipfolder"])
        .output()
        .unwrap();
    assert_eq!(
        run_folder.status.code(),
        Some(0),
        "{}",
        stderr_str(&run_folder)
    );
    let out = stdout_str(&run_folder);
    assert!(out.contains("MOD=shipfolder\n"), "{out}");
    assert!(
        out.contains(&format!(
            "DIR={}\n",
            shipped_modules.join("shipfolder").display()
        )),
        "{out}"
    );
    assert!(
        out.contains(&format!("LIB={}\n", shipped_lib.display())),
        "{out}"
    );

    // 3. Caller-provided SKOGAI_LIB wins over shipped lib/.
    let custom_lib = tmp.path().join("custom-lib");
    let run_override = isolated_cmd(&exe, tmp.path(), &home)
        .env("SKOGAI_LOCAL_DIR", &local)
        .env("SKOGAI_SYSTEM_DIR", &sys)
        .env("SKOGAI_LIB", &custom_lib)
        .env("PATH", "/usr/bin:/bin")
        .args(["shipmod", "override"])
        .output()
        .unwrap();
    assert_eq!(run_override.status.code(), Some(0));
    assert!(
        stdout_str(&run_override).contains(&format!("LIB={}\n", custom_lib.display())),
        "{}",
        stdout_str(&run_override)
    );

    // 4. Local layer shadows shipped layer.
    write_exec(
        &local.join("commands/skogai-shipmod"),
        "#!/bin/sh\necho WINNER=local\n",
    );
    let shadowed_run = isolated_cmd(&exe, tmp.path(), &home)
        .env("SKOGAI_LOCAL_DIR", &local)
        .env("SKOGAI_SYSTEM_DIR", &sys)
        .env("PATH", "/usr/bin:/bin")
        .args(["shipmod"])
        .output()
        .unwrap();
    assert_eq!(shadowed_run.status.code(), Some(0));
    assert_eq!(stdout_str(&shadowed_run).trim(), "WINNER=local");
}

#[test]
fn dual_module_discovery_and_module_dir_dispatch() {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let env_cmds = tmp.path().join("env_cmds");
    let local = tmp.path().join("local");
    let cfg = tmp.path().join("cfg");
    let sys = tmp.path().join("sys");
    let path_bin = tmp.path().join("pathbin");
    for d in [&home, &env_cmds, &local, &cfg, &sys, &path_bin] {
        fs::create_dir_all(d).unwrap();
    }

    let report_body = "#!/bin/sh\nprintf 'WHO=%s\\nMOD=%s\\nDIR=%s\\n' \"$0\" \"$SKOGAI_MODULE\" \"$SKOGAI_MODULE_DIR\"\n";

    // Single-file without sibling dir -> SKOGAI_MODULE_DIR == <dir>.
    write_exec(&env_cmds.join("skogai-solo"), report_body);
    // Single-file WITH sibling dir -> SKOGAI_MODULE_DIR == <dir>/<name>.
    write_exec(&local.join("commands/skogai-withdir"), report_body);
    fs::create_dir_all(local.join("commands/withdir")).unwrap();
    // Folder module with both skogai-<name> and argc.sh -> prefers skogai-<name>.
    write_exec(&cfg.join("commands/foldboth/skogai-foldboth"), report_body);
    write_exec(
        &cfg.join("commands/foldboth/argc.sh"),
        "#!/bin/sh\nexit 99\n",
    );
    // Folder module with argc.sh only.
    write_exec(&sys.join("commands/foldargc/argc.sh"), report_body);
    // Folder module on PATH must NOT be discovered.
    write_exec(&path_bin.join("pathfold/argc.sh"), report_body);

    let run = |args: &[&str]| {
        isolated_cmd(Path::new(bin()), tmp.path(), &home)
            .env("SKOGAI_COMMANDS", &env_cmds)
            .env("SKOGAI_LOCAL_DIR", &local)
            .env("SKOGAI_CONFIG_DIR", &cfg)
            .env("SKOGAI_SYSTEM_DIR", &sys)
            .env("PATH", format!("{}:/usr/bin:/bin", path_bin.display()))
            .args(args)
            .output()
            .unwrap()
    };

    // Check `commands --json` exposes every layer name.
    let list = run(&["--json", "commands"]);
    assert_eq!(list.status.code(), Some(0), "{}", stderr_str(&list));
    let val: Value = serde_json::from_str(&stdout_str(&list)).unwrap();
    let cmds = val["commands"].as_array().unwrap();
    let layer_of = |name: &str| {
        cmds.iter()
            .find(|c| c["name"] == name && c["shadowed"] == false)
            .unwrap_or_else(|| panic!("missing {name} in {cmds:?}"))["layer"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(layer_of("solo"), "env");
    assert_eq!(layer_of("withdir"), "local");
    assert_eq!(layer_of("foldboth"), "config");
    assert_eq!(layer_of("foldargc"), "system");
    assert!(!cmds.iter().any(|c| c["name"] == "pathfold"));

    // Check `doctor --json` preserves backwards-compatible `source` alongside `layer`.
    let doc = run(&["--json", "doctor"]);
    assert_eq!(doc.status.code(), Some(0), "{}", stderr_str(&doc));
    let doc_val: Value = serde_json::from_str(&stdout_str(&doc)).unwrap();
    let ext_cmds = doc_val["external_commands"].as_array().unwrap();
    let foldargc_doc = ext_cmds.iter().find(|c| c["name"] == "foldargc").unwrap();
    assert_eq!(foldargc_doc["source"], "commands_dir");
    assert_eq!(foldargc_doc["layer"], "system");

    // Dispatch each variant and check SKOGAI_MODULE + SKOGAI_MODULE_DIR.
    let solo = run(&["solo"]);
    assert_eq!(solo.status.code(), Some(0));
    assert!(stdout_str(&solo).contains(&format!("MOD=solo\nDIR={}\n", env_cmds.display())));

    let withdir = run(&["withdir"]);
    assert_eq!(withdir.status.code(), Some(0));
    assert!(stdout_str(&withdir).contains(&format!(
        "MOD=withdir\nDIR={}\n",
        local.join("commands/withdir").display()
    )));

    let foldboth = run(&["foldboth"]);
    assert_eq!(foldboth.status.code(), Some(0));
    let foldboth_out = stdout_str(&foldboth);
    assert!(foldboth_out.contains("skogai-foldboth\n"), "{foldboth_out}");
    assert!(foldboth_out.contains(&format!(
        "MOD=foldboth\nDIR={}\n",
        cfg.join("commands/foldboth").display()
    )));

    let foldargc = run(&["foldargc"]);
    assert_eq!(foldargc.status.code(), Some(0));
    let foldargc_out = stdout_str(&foldargc);
    assert!(foldargc_out.contains("argc.sh\n"), "{foldargc_out}");
    assert!(foldargc_out.contains(&format!(
        "MOD=foldargc\nDIR={}\n",
        sys.join("commands/foldargc").display()
    )));

    // PATH folder module is unknown.
    let missing = run(&["pathfold"]);
    assert_eq!(missing.status.code(), Some(2));
}

#[test]
fn skogai_env_precedence_and_allowlist_blocking() {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let local = tmp.path().join("local");
    let cfg = tmp.path().join("cfg");
    let sys = tmp.path().join("sys");
    for d in [&home, &local, &cfg, &sys] {
        fs::create_dir_all(d).unwrap();
    }

    fs::write(
        sys.join("skogai.env"),
        concat!(
            "# system layer\n",
            "PATH=/evil/sys\n",
            "LD_PRELOAD=/evil.so\n",
            "SKOGAI_COMMANDS=/evil/sys\n",
            "SKOGAI_PROBE_SYS=from-sys\n",
            "SKOGAI_PROBE_SHARED=from-sys\n",
            "SKOGAI_PROBE_CALLER=from-sys\n",
            "SKOGAI_PROBE_EMPTY=from-sys\n",
        ),
    )
    .unwrap();
    fs::write(
        cfg.join("skogai.env"),
        concat!(
            "SKOGAI_LOCAL_DIR=/evil/cfg\n",
            "SKOGAI_CONFIG_DIR=/evil/cfg\n",
            "SKOGAI_STATE_DIR=/evil/cfg\n",
            "SKOGAI_SYSTEM_DIR=/evil/cfg\n",
            "SKOGAI_JSON=1\n",
            "SKOGAI_AGENT=evil-agent\n",
            "SKOGAI_PROBE_CFG=from-cfg\n",
            "SKOGAI_PROBE_SHARED=from-cfg\n",
        ),
    )
    .unwrap();
    fs::write(
        local.join("skogai.env"),
        concat!(
            "SKOGAI_LOG=/evil/log\n",
            "SKOGAI_QUIET=1\n",
            "SKOGAI_VERBOSE=3\n",
            "SKOGAI_COLOR=always\n",
            "SKOGAI_LIB=/evil/lib\n",
            "SKOGAI_MODULE=evil\n",
            "SKOGAI_MODULE_DIR=/evil/mod\n",
            "SKOGAI_ARGC_ROOT=/evil/argc\n",
            "SKOGAI_PROBE_SHARED=from-local\n",
            "SKOGAI_PROBE_CALLER=from-local\n",
            "SKOGAI_PROBE_EMPTY=from-local\n",
        ),
    )
    .unwrap();

    write_exec(
        &local.join("commands/skogai-probe"),
        concat!(
            "#!/bin/sh\n",
            "printf 'SYS=%s\\n' \"$SKOGAI_PROBE_SYS\"\n",
            "printf 'CFG=%s\\n' \"$SKOGAI_PROBE_CFG\"\n",
            "printf 'SHARED=%s\\n' \"$SKOGAI_PROBE_SHARED\"\n",
            "printf 'CALLER=%s\\n' \"$SKOGAI_PROBE_CALLER\"\n",
            "printf 'EMPTY=%s\\n' \"${SKOGAI_PROBE_EMPTY-unset}\"\n",
            "printf 'PATH=%s\\n' \"$PATH\"\n",
            "printf 'LD_PRELOAD=%s\\n' \"${LD_PRELOAD-unset}\"\n",
            "printf 'SKOGAI_COMMANDS=%s\\n' \"${SKOGAI_COMMANDS-unset}\"\n",
            "printf 'SKOGAI_LOCAL_DIR=%s\\n' \"$SKOGAI_LOCAL_DIR\"\n",
            "printf 'SKOGAI_CONFIG_DIR=%s\\n' \"$SKOGAI_CONFIG_DIR\"\n",
            "printf 'SKOGAI_SYSTEM_DIR=%s\\n' \"$SKOGAI_SYSTEM_DIR\"\n",
            "printf 'SKOGAI_JSON=%s\\n' \"${SKOGAI_JSON-unset}\"\n",
            "printf 'SKOGAI_QUIET=%s\\n' \"${SKOGAI_QUIET-unset}\"\n",
            "printf 'SKOGAI_VERBOSE=%s\\n' \"${SKOGAI_VERBOSE-unset}\"\n",
            "printf 'SKOGAI_COLOR=%s\\n' \"${SKOGAI_COLOR-unset}\"\n",
            "printf 'SKOGAI_AGENT=%s\\n' \"${SKOGAI_AGENT-unset}\"\n",
            "printf 'SKOGAI_LIB=%s\\n' \"${SKOGAI_LIB-unset}\"\n",
            "printf 'SKOGAI_MODULE=%s\\n' \"$SKOGAI_MODULE\"\n",
            "printf 'SKOGAI_MODULE_DIR=%s\\n' \"$SKOGAI_MODULE_DIR\"\n",
            "printf 'SKOGAI_ARGC_ROOT=%s\\n' \"${SKOGAI_ARGC_ROOT-unset}\"\n",
            "printf 'SKOGAI_LOG=%s\\n' \"${SKOGAI_LOG-unset}\"\n",
        ),
    );

    let out = isolated_cmd(Path::new(bin()), tmp.path(), &home)
        .env("SKOGAI_LOCAL_DIR", &local)
        .env("SKOGAI_CONFIG_DIR", &cfg)
        .env("SKOGAI_SYSTEM_DIR", &sys)
        .env("SKOGAI_PROBE_CALLER", "from-caller")
        .env("SKOGAI_PROBE_EMPTY", "")
        .env("PATH", "/usr/bin:/bin")
        .arg("probe")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let text = stdout_str(&out);

    for expected in [
        "SYS=from-sys",
        "CFG=from-cfg",
        "SHARED=from-local",
        "CALLER=from-caller",
        "EMPTY=",
        "PATH=/usr/bin:/bin",
        "LD_PRELOAD=unset",
        "SKOGAI_COMMANDS=unset",
        &format!("SKOGAI_LOCAL_DIR={}", local.display()),
        &format!("SKOGAI_CONFIG_DIR={}", cfg.display()),
        &format!("SKOGAI_SYSTEM_DIR={}", sys.display()),
        "SKOGAI_JSON=unset",
        "SKOGAI_QUIET=unset",
        "SKOGAI_VERBOSE=unset",
        "SKOGAI_COLOR=unset",
        "SKOGAI_AGENT=unset",
        "SKOGAI_MODULE=probe",
        &format!("SKOGAI_MODULE_DIR={}", local.join("commands").display()),
        "SKOGAI_ARGC_ROOT=unset",
        "SKOGAI_LOG=unset",
    ] {
        assert!(
            text.lines().any(|l| l == expected),
            "missing `{expected}` in:\n{text}"
        );
    }
    assert!(
        !text.contains("/evil"),
        "blocked key leaked into env:\n{text}"
    );
}

#[test]
fn live_cached_argc_to_kdl_hit_invalidation_sidecar_and_fallback() {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let cmds_dir = tmp.path().join("commands");
    let fake_bin = tmp.path().join("bin");
    let cache_root = tmp.path().join("xdg-cache");
    let export_file = tmp.path().join("export.json");
    let argc_log = tmp.path().join("argc.log");
    for d in [&home, &cmds_dir, &fake_bin] {
        fs::create_dir_all(d).unwrap();
    }

    fs::write(&export_file, NOTES_EXPORT).unwrap();
    let fake_argc = fake_bin.join("argc");
    write_exec(
        &fake_argc,
        "#!/bin/sh\necho \"$1 $2\" >> \"$ARGC_LOG\"\ncase $1 in\n--argc-export) /bin/cat \"$EXPORT\" ;;\n*) exit 9 ;;\nesac\n",
    );

    // Folder argc module using `skogai_exec` (no `--argc-eval` literal, no sidecar).
    let module_exe = cmds_dir.join("notes/argc.sh");
    write_exec(
        &module_exe,
        "#!/usr/bin/env bash\n# @describe Keep notes\nsource \"${SKOGAI_LIB:?}/module.sh\"\nskogai_exec \"$0\" \"$@\"\n",
    );

    let run_commands = |path_dir: &Path| -> Value {
        let out = isolated_cmd(Path::new(bin()), tmp.path(), &home)
            .env("XDG_CACHE_HOME", &cache_root)
            .env("SKOGAI_COMMANDS", &cmds_dir)
            .env("SKOGAI_SYSTEM_DIR", tmp.path().join("sys"))
            .env("EXPORT", &export_file)
            .env("ARGC_LOG", &argc_log)
            .env("PATH", path_dir)
            .args(["--json", "commands"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
        let report: Value = serde_json::from_str(&stdout_str(&out)).unwrap();
        report["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "notes" && c["shadowed"] == false)
            .unwrap()
            .clone()
    };

    let notes_argc_calls = || {
        fs::read_to_string(&argc_log)
            .unwrap()
            .lines()
            .filter(|line| line.contains("notes/argc.sh"))
            .count()
    };

    // 1. Cold cache: invokes fake argc once for `notes`, returns spec == "argc", populates XDG cache.
    let first = run_commands(&fake_bin);
    assert_eq!(first["spec"], "argc");
    assert_eq!(first["effect"], "write");
    assert_eq!(first["description"], "Keep notes");
    assert_eq!(notes_argc_calls(), 1);
    let cache_dir = cache_root.join("skogai/kdl");
    let cache_files: Vec<PathBuf> = fs::read_dir(&cache_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("notes-"))
        })
        .collect();
    assert_eq!(cache_files.len(), 1);

    // 2. Warm cache hit: does NOT invoke fake argc again (even when PATH has no argc).
    let empty_bin = tmp.path().join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let second = run_commands(&empty_bin);
    assert_eq!(second["spec"], "argc");
    assert_eq!(second["description"], "Keep notes");
    assert_eq!(notes_argc_calls(), 1);

    // 3. mtime invalidation: updating the script's mtime misses cache and re-runs argc.
    fs::write(
        &export_file,
        NOTES_EXPORT.replace("Keep notes", "Updated notes"),
    )
    .unwrap();
    let newer = SystemTime::now() + Duration::from_secs(10);
    fs::OpenOptions::new()
        .write(true)
        .open(&module_exe)
        .unwrap()
        .set_modified(newer)
        .unwrap();
    let third = run_commands(&fake_bin);
    assert_eq!(third["spec"], "argc");
    assert_eq!(third["description"], "Updated notes");
    assert_eq!(notes_argc_calls(), 2);

    // 4. Fresh sidecar (mtime >= exe) wins without calling argc.
    let sidecar = cmds_dir.join("notes/argc.sh.usage.kdl");
    fs::write(&sidecar, "cmd notes help=\"From sidecar\" effect=read\n").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(newer + Duration::from_secs(5))
        .unwrap();
    let fourth = run_commands(&fake_bin);
    assert_eq!(fourth["spec"], "sidecar");
    assert_eq!(fourth["description"], "From sidecar");
    assert_eq!(notes_argc_calls(), 2);

    // 5. Stale sidecar (mtime < exe): live argc wins when available...
    fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(newer - Duration::from_secs(60))
        .unwrap();
    let fifth = run_commands(&fake_bin);
    assert_eq!(fifth["spec"], "argc");
    assert_eq!(fifth["description"], "Updated notes");

    // ...and falls back to the stale sidecar when argc is missing and cache is cold.
    fs::remove_dir_all(&cache_dir).unwrap();
    let sixth = run_commands(&empty_bin);
    assert_eq!(sixth["spec"], "sidecar");
    assert_eq!(sixth["description"], "From sidecar");

    // 6. Missing argc and no sidecar falls through cleanly to bare.
    fs::remove_file(&sidecar).unwrap();
    let seventh = run_commands(&empty_bin);
    assert_eq!(seventh["spec"], "bare");
}
