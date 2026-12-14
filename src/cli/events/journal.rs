//! The turn journal: one markdown entry per turn, made from the turn's rows in the log.

use std::path::Path;

use serde_json::Value;

use super::rows::FromEnd;

/// The rows of one turn, oldest first. They sit at the end of the log, after the turn's
/// UserPromptSubmit, so this reads backwards and stops there. Subagents share the turn's
/// `prompt_id`, and their rows are left out.
pub fn turn_rows(log: &Path, prompt_id: &str) -> Vec<Value> {
    let mut rows = Vec::new();
    if prompt_id.is_empty() {
        return rows;
    }
    let Ok(lines) = FromEnd::open(log) else {
        return rows;
    };
    for line in lines.filter(|line| line.contains(prompt_id)) {
        let Ok(row) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let input = &row["input"];
        if input["prompt_id"] != prompt_id || !input["agent_id"].is_null() {
            continue;
        }
        let first = row["event"] == "UserPromptSubmit";
        rows.push(row);
        if first {
            break;
        }
    }
    rows.reverse();
    rows
}

/// The journal entry for a turn. `stop` is the Stop event's input.
pub fn entry(stop: &Value, rows: &[Value], root: &Path, time: &str) -> String {
    let id: String = stop["prompt_id"]
        .as_str()
        .unwrap_or("unknown")
        .chars()
        .take(8)
        .collect();
    let prompt = rows
        .iter()
        .find(|row| row["event"] == "UserPromptSubmit")
        .and_then(|row| row["input"]["prompt"].as_str())
        .unwrap_or_default();
    let reply = stop["last_assistant_message"]
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or("_(no text)_");
    let actions: Vec<String> = rows.iter().filter_map(|row| action(row, root)).collect();

    let mut parts = vec![
        format!("## {time} · turn {id}"),
        "**User**".to_string(),
        quote(prompt.trim()),
        "**Assistant**".to_string(),
        reply.to_string(),
    ];
    if !actions.is_empty() {
        parts.push("**Actions**".to_string());
        parts.push(actions.join("\n"));
    }
    // A blank line between entries.
    parts.join("\n\n") + "\n\n"
}

fn quote(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            if line.is_empty() {
                ">".to_string()
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// One line per tool use. File tools show the path relative to the git root.
fn action(row: &Value, root: &Path) -> Option<String> {
    let failed = match row["event"].as_str()? {
        "PostToolUse" => "",
        "PostToolUseFailure" => " (failed)",
        _ => return None,
    };
    let tool = row["input"]["tool_name"].as_str().unwrap_or("unknown");
    let input = &row["input"]["tool_input"];
    let text = if tool == "Bash" {
        let command = input["command"].as_str().unwrap_or_default();
        format!("Bash: `{}`", first_line(command))
    } else if let Some(path) = input["file_path"].as_str().or(input["path"].as_str()) {
        let shown = Path::new(path)
            .strip_prefix(root)
            .unwrap_or(Path::new(path));
        format!("{tool} `{}`", shown.display())
    } else {
        // The first argument that is text says the most about a tool this does not know.
        let first = input
            .as_object()
            .and_then(|input| input.values().find_map(Value::as_str));
        match first {
            Some(first) => format!("{tool}: {}", first_line(first)),
            None => tool.to_string(),
        }
    };
    Some(format!("- {text}{failed}"))
}

/// The first line, cut at 120 characters.
pub fn first_line(text: &str) -> String {
    let line = text.split('\n').next().unwrap_or_default();
    match line.char_indices().nth(120) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn first_line_cuts_on_characters() {
        assert_eq!(first_line("a\nb"), "a");
        assert_eq!(first_line(&"å".repeat(120)), "å".repeat(120));
        assert_eq!(
            first_line(&"å".repeat(121)),
            format!("{}…", "å".repeat(120))
        );
    }

    #[test]
    fn actions_show_the_argument_that_matters() {
        let line = |tool: &str, input: Value| {
            action(
                &json!({"event": "PostToolUse", "input": {"tool_name": tool, "tool_input": input}}),
                Path::new("/r"),
            )
            .unwrap()
        };
        assert_eq!(line("Bash", json!({"command": "ls\npwd"})), "- Bash: `ls`");
        assert_eq!(line("Edit", json!({"file_path": "/r/a/b"})), "- Edit `a/b`");
        assert_eq!(line("Glob", json!({"path": "/other"})), "- Glob `/other`");
        // In the order Claude sent them, not sorted.
        assert_eq!(
            line("Grep", json!({"limit": 3, "pattern": "x", "mode": "y"})),
            "- Grep: x"
        );
        assert_eq!(line("TaskList", json!({})), "- TaskList");
    }
}
