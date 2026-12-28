//! `skogai events hook <Event>`.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use super::settings::Settings;
use super::{HookArgs, PublishArgs, git, journal, publish, rows};
use crate::context::{SkogaiContext, find_git_root};
use crate::error::SkogaiError;

/// The Claude Code hook events the plugin handles.
///
/// WorktreeCreate and WorktreeRemove are left out on purpose: a WorktreeCreate hook replaces
/// Claude Code's own `git worktree` step, so one that only logs would break worktrees.
pub const HOOK_EVENTS: &[&str] = &[
    "ConfigChange",
    "CwdChanged",
    "DirectoryAdded",
    "Elicitation",
    "ElicitationResult",
    "FileChanged",
    "InstructionsLoaded",
    "Interrupt",
    "MessageDisplay",
    "Notification",
    "PermissionDenied",
    "PermissionRequest",
    "PostCompact",
    "PostModelSwitch",
    "PostToolBatch",
    "PostToolUse",
    "PostToolUseFailure",
    "PreCompact",
    "PreModelSwitch",
    "PreSkillShellCommand",
    "PreToolUse",
    "SessionEnd",
    "SessionStart",
    "Setup",
    "Stop",
    "StopFailure",
    "SubagentStart",
    "SubagentStop",
    "TaskCompleted",
    "TaskCreated",
    "TeammateIdle",
    "UserPromptExpansion",
    "UserPromptSubmit",
];

/// The plugin's hooks/hooks.json: the status-line module and one command per event.
#[must_use]
pub fn hooks_json() -> Value {
    let hooks = HOOK_EVENTS.iter().map(|event| {
        // Exit 2 blocks the event, and it is also what an older skogai that does not know
        // `events hook` exits with.
        let mut hook = json!({
            "type": "command",
            "command": format!("skogai events hook {event} || exit 1"),
        });
        // Claude Code holds streamed text until a synchronous hook returns.
        if *event == "MessageDisplay" {
            hook["async"] = json!(true);
        }
        let mut group = json!({});
        // Fires only for the literal filenames in its matcher.
        if *event == "FileChanged" {
            group["matcher"] = json!(".envrc|.env|mise.toml|.mise.toml|.mcp.json");
        }
        group["hooks"] = json!([hook]);
        ((*event).to_string(), json!([group]))
    });
    json!({
        "modules": ["./register.ts"],
        "hooks": hooks.collect::<serde_json::Map<_, _>>(),
    })
}

#[derive(Serialize)]
struct Row<'a> {
    ts: String,
    event: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    action: &'a str,
    /// The hc (herdr-core) terminal the session runs in: hook input only has the session id.
    #[serde(skip_serializing_if = "str::is_empty")]
    terminal: &'a str,
    input: &'a Value,
}

pub fn run(args: &HookArgs, ctx: &SkogaiContext) -> Result<(), SkogaiError> {
    let settings = Settings::new(|key: &str| std::env::var(key).ok());
    if !settings.on("enabled") {
        return Ok(());
    }
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|source| SkogaiError::Io { path: None, source })?;
    let input: Value = serde_json::from_str(&text)
        .map_err(|e| SkogaiError::Runtime(format!("the hook input is not JSON: {e}")))?;

    let event = input["hook_event_name"].as_str().unwrap_or(&args.event);
    let cwd = input["cwd"]
        .as_str()
        .filter(|cwd| !cwd.is_empty())
        .map_or_else(|| ctx.cwd.clone(), PathBuf::from);
    let repo = find_git_root(&cwd.canonicalize().unwrap_or_else(|_| cwd.clone()));
    let root = repo.as_deref().unwrap_or(&cwd);
    let log = settings.log(root);

    // Log the event whatever happened, then report what went wrong.
    let mut done = Vec::new();
    let acted = match &repo {
        Some(repo) => act(event, &input, repo, &settings, &mut done),
        None => Ok(()),
    };
    if settings.logs(event) {
        let row = Row {
            ts: jiff::Timestamp::now()
                .strftime("%Y-%m-%dT%H:%M:%S.%3fZ")
                .to_string(),
            event,
            action: &done.join(", "),
            terminal: &std::env::var("HC_TERMINAL_ID").unwrap_or_default(),
            input: &input,
        };
        rows::append(&log, &[row])?;
    }
    acted?;

    if event == "SessionEnd"
        && settings.on("publish_on_end")
        && let Some(session) = input["session_id"].as_str().filter(|id| !id.is_empty())
    {
        let args = PublishArgs {
            session: Some(session.to_string()),
            ..PublishArgs::default()
        };
        // An unpublished session is not worth a hook error: `skogai events publish` still works.
        let _ = publish::publish(&args, &log, root, &ctx.log_file.path, &publish::silent());
    }
    Ok(())
}

/// Do what the settings switch on for `event`, and say what was done in `done`.
fn act<F: Fn(&str) -> Option<String>>(
    event: &str,
    input: &Value,
    root: &Path,
    settings: &Settings<F>,
    done: &mut Vec<String>,
) -> Result<(), SkogaiError> {
    match event {
        "SessionStart" => {}
        "UserPromptSubmit" => done.extend(git::steps(root, "prompt", settings)),
        "Stop" => {
            if settings.on("journal") {
                let path = settings.journal(root);
                write_journal(input, &settings.log(root), root, &path)?;
                done.push("journal entry".to_string());
                if settings.on("commit_journal") {
                    done.extend(git::commit_journal(root, &path).map(str::to_string));
                }
            }
            done.extend(git::steps(root, "stop", settings));
        }
        _ => return Ok(()),
    }
    if settings.on("write_state") {
        git::write_state(root, &settings.state_dir(root))?;
        done.push("wrote state".to_string());
    }
    Ok(())
}

fn write_journal(stop: &Value, log: &Path, root: &Path, path: &Path) -> Result<(), SkogaiError> {
    let turn = journal::turn_rows(log, stop["prompt_id"].as_str().unwrap_or_default());
    let time = jiff::ZonedDateTime::now()
        .strftime("%Y-%m-%d %H:%M")
        .to_string();
    let entry = journal::entry(stop, &turn, root, &time);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| SkogaiError::io(dir, e))?;
    }
    OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .and_then(|mut file| file.write_all(entry.as_bytes()))
        .map_err(|e| SkogaiError::io(path, e))
}
