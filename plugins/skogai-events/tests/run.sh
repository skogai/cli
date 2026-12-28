#!/usr/bin/env bash
# Tests the plugin without a Claude session: runs the commands in hooks.json the
# way Claude Code does, with sample hook input in a throwaway git repo, and
# checks the log, the journal entry, what got staged and what was published.
# Usage: tests/run.sh   (tests the `skogai` on PATH; needs jq and git)
set -euo pipefail

hooks=$(cd "$(dirname "$0")/.." && pwd)/hooks/hooks.json
repo=$(mktemp -d)
trap 'rm -rf "$repo"' EXIT
# Nothing here may read the caller's setup or write to the real hub.
unset SKOGAI_JSON SKOGAI_LOCAL_DIR HC_TERMINAL_ID
export SKOGAI_STATE_DIR=$repo/state SKOGAI_LOG=$repo/hub.jsonl
# Global git hooks may reject the test identity.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
for var in $(compgen -e CLAUDE_PLUGIN_OPTION_ || true); do unset "$var"; done
git -C "$repo" init -q
git -C "$repo" config user.name test
git -C "$repo" config user.email test@example.com
mkdir -p "$repo/src"
echo hi >"$repo/src/a.txt"

fail=0
check() { # check <name> <expected> <actual>
  if [[ $2 == "$3" ]]; then
    echo "ok   $1"
  else
    echo "FAIL $1"
    diff <(echo "$2") <(echo "$3") | sed 's/^/     /' || true
    fail=1
  fi
}

# One hook row: event name, prompt_id, then extra fields as a JSON object.
row() { jq -nc --arg e "$1" --arg p "$2" --arg cwd "$repo/src" --argjson x "${3:-{\}}" \
  '{session_id: "s1", cwd: $cwd, prompt_id: $p, hook_event_name: $e} + $x'; }

# hook <Event>: run the event's command from hooks.json, input on stdin.
hook() { sh -c "$(jq -r --arg e "$1" '.hooks[$e][0].hooks[0].command' "$hooks")"; }

p=11111111-aaaa-bbbb-cccc-000000000000
other=22222222-aaaa-bbbb-cccc-000000000000

# Defaults, with no mod settings set: every event is logged, and nothing else
# happens (no journal, no state files, nothing staged or committed).
row UserPromptSubmit $p '{"prompt": "default"}' | hook UserPromptSubmit
row Stop $p '{"last_assistant_message": "x"}' | hook Stop
check "defaults: log only, nothing journaled, written or staged" \
  "logs event.jsonl|UserPromptSubmit Stop|" \
  "$(ls -A "$repo/.skogai") $(ls -A "$repo/.skogai/logs")|$(jq -r .event "$repo/.skogai/logs/event.jsonl" | paste -sd' ')|$(git -C "$repo" diff --cached --name-only)"
rm -rf "$repo/.skogai"

# Mod settings as Claude Code exports them.
export CLAUDE_PLUGIN_OPTION_ENABLED=true CLAUDE_PLUGIN_OPTION_JOURNAL=true \
  CLAUDE_PLUGIN_OPTION_COMMIT_JOURNAL=true \
  CLAUDE_PLUGIN_OPTION_WRITE_STATE=true

row UserPromptSubmit $other '{"prompt": "an older turn"}' | hook UserPromptSubmit
row UserPromptSubmit $p '{"prompt": "hello\n\nsecond line\n"}' | hook UserPromptSubmit
row PostToolUse $p '{"tool_name": "Bash", "tool_input": {"command": "echo hi\necho more"}}' | hook PostToolUse
row PostToolUse $p '{"tool_name": "Bash", "tool_input": {"command": "ls"}, "agent_id": "sub1"}' | hook PostToolUse
row PostToolUseFailure $p "{\"tool_name\": \"Read\", \"tool_input\": {\"file_path\": \"$repo/src/a.txt\"}}" | hook PostToolUseFailure
row PostToolUse $other '{"tool_name": "Bash", "tool_input": {"command": "not this turn"}}' | hook PostToolUse
row Stop $p '{"last_assistant_message": "done"}' | CLAUDE_PLUGIN_OPTION_STAGE_ON_STOP=true hook Stop

log="$repo/.skogai/logs/event.jsonl"
check "log is at the git root, one row per event" \
  "UserPromptSubmit UserPromptSubmit PostToolUse PostToolUse PostToolUseFailure PostToolUse Stop" \
  "$(jq -r .event "$log" | paste -sd' ')"
check "each row says what was done, and log-only events have no action" \
  "wrote state|wrote state|-|-|-|-|journal entry, committed journal, git add -A, wrote state" \
  "$(jq -r '.action // "-"' "$log" | paste -sd'|')"

expected="## <ts> · turn 11111111

**User**

> hello
>
> second line

**Assistant**

done

**Actions**

- Bash: \`echo hi\`
- Read \`src/a.txt\` (failed)"
check "journal entry at the git root" "$expected" \
  "$(sed -E '1s/^## .{16} ·/## <ts> ·/' "$repo/.skogai/logs/journal.md")"
check "only the journal is committed, never the log" \
  ".skogai/logs/journal.md" \
  "$(git -C "$repo" show --name-only --format= HEAD)"
check "work is staged, not committed" "src/a.txt" \
  "$(git -C "$repo" diff --cached --name-only | grep -v '^.skogai/logs/')"
check "state files written" "git-diff git-diff-cached wt-step-diff" \
  "$(cd "$repo/.skogai/tmp" && ls | paste -sd' ')"

# events filters, log_path moves the log.
for event in PreToolUse PostToolUse; do
  row $event $p | CLAUDE_PLUGIN_OPTION_EVENTS='Post*' CLAUDE_PLUGIN_OPTION_LOG_PATH=other.jsonl hook $event
done
check "settings: only listed events, at log_path" "PostToolUse" "$(jq -r .event "$repo/other.jsonl")"

# A session in an hc terminal says which one; outside hc the field is left out.
for terminal in t1fw ''; do
  row PreToolUse $p | HC_TERMINAL_ID=$terminal CLAUDE_PLUGIN_OPTION_LOG_PATH=terminal.jsonl hook PreToolUse
done
row PreToolUse $p | CLAUDE_PLUGIN_OPTION_LOG_PATH=terminal.jsonl hook PreToolUse
check "rows carry the hc terminal, only inside hc" "t1fw|-|-" \
  "$(jq -r 'if has("terminal") then .terminal else "-" end' "$repo/terminal.jsonl" | paste -sd'|')"

# journal off: no entry, nothing committed.
commits=$(git -C "$repo" rev-list --count HEAD)
row Stop $p '{"last_assistant_message": "x"}' | CLAUDE_PLUGIN_OPTION_JOURNAL=false hook Stop
check "settings: journal off writes and commits nothing" "1 $commits" \
  "$(grep -c '^## ' "$repo/.skogai/logs/journal.md") $(git -C "$repo" rev-list --count HEAD)"

# commit_journal is off unless set: the entry is written, nothing is committed or staged.
git init -q "$repo/uncommitted"
row Stop $p '{"last_assistant_message": "x"}' | jq -c --arg cwd "$repo/uncommitted" '.cwd = $cwd' |
  env -u CLAUDE_PLUGIN_OPTION_COMMIT_JOURNAL CLAUDE_PLUGIN_OPTION_WRITE_STATE=false \
    sh -c "$(jq -r '.hooks.Stop[0].hooks[0].command' "$hooks")"
check "settings: journal alone writes the entry and commits nothing" "journal entry|1|0|" \
  "$(jq -r .action "$repo/uncommitted/.skogai/logs/event.jsonl")|$(grep -c '^## ' "$repo/uncommitted/.skogai/logs/journal.md")|$(git -C "$repo/uncommitted" rev-list --all --count)|$(git -C "$repo/uncommitted" diff --cached --name-only)"
rm -rf "$repo/uncommitted"

# An ignored journal is written, never committed, and not a failure.
mkdir "$repo/ignored"
git -C "$repo/ignored" init -q
echo '/.skogai/logs/' >"$repo/ignored/.gitignore"
err=$(row Stop $p '{"last_assistant_message": "x"}' | jq -c --arg cwd "$repo/ignored" '.cwd = $cwd' |
  CLAUDE_PLUGIN_OPTION_WRITE_STATE=false hook Stop 2>&1)
check "an ignored journal is written but not committed" "journal entry|1|" \
  "$(jq -r .action "$repo/ignored/.skogai/logs/event.jsonl")|$(grep -c '^## ' "$repo/ignored/.skogai/logs/journal.md")|$err"
rm -rf "$repo/ignored"

# enabled off: nothing at all.
before=$(wc -l <"$log")
CLAUDE_PLUGIN_OPTION_ENABLED=false hook UserPromptSubmit <<<"$(row UserPromptSubmit $p)"
CLAUDE_PLUGIN_OPTION_ENABLED=false hook Stop <<<"$(row Stop $p '{"last_assistant_message": "x"}')"
check "settings: enabled false logs and journals nothing" "$before 1" \
  "$(wc -l <"$log") $(grep -c '^## ' "$repo/.skogai/logs/journal.md")"

# Every event in hooks.json logs its row. (`cargo test` checks that hooks.json is
# what skogai generates.)
events=$(jq -r '.hooks | keys[]' "$hooks" | sort)
: >"$log"
for event in $events; do
  row "$event" $p | SKOGAI_LOG=$repo/every.jsonl hook "$event"
done
check "every event logs its row" "$events" "$(jq -r .event "$log" | sort)"

# A failed log write must not exit 2, which would block the event.
check "a failed log write exits 1, never 2" 1 \
  "$(row PreModelSwitch $p | CLAUDE_PLUGIN_OPTION_LOG_PATH=/dev/full hook PreModelSwitch 2>/dev/null; echo $?)"
# Nor an older skogai, whose "unknown command" is exit 2.
mkdir "$repo/old"
printf '#!/bin/sh\nexit 2\n' >"$repo/old/skogai"
chmod +x "$repo/old/skogai"
check "an older skogai exits 1, never 2" 1 \
  "$(row PreToolUse $p | PATH=$repo/old:$PATH hook PreToolUse 2>/dev/null; echo $?)"
check "input that is not JSON exits 1, never 2" 1 "$(hook PreToolUse <<<nope 2>/dev/null; echo $?)"

# skogai events: a session goes to the hub as start + end with a reference,
# once, and expand follows the reference back to the detailed rows.
hub="$repo/hub.jsonl"
publish() { (cd "$repo/src" && skogai events "$@" 2>/dev/null); }
publish publish --goal "test goal"
check "hub: start and end row for the session, with a reference" \
  "start end|s1|test goal|$(wc -l <"$log")" \
  "$(jq -r .event "$hub" | paste -sd' ')|$(jq -r 'select(.event == "end") | .run' "$hub")|$(jq -r 'select(.event == "end") | .input.goal' "$hub")|$(jq -r 'select(.event == "end") | .input.ref.rows' "$hub")"
check "hub: a session is published once" "1 2" "$(publish publish; echo $?) $(wc -l <"$hub")"
check "hub: expand returns the detailed rows" "$(wc -l <"$log")" "$(publish expand s1 | wc -l)"
check "hub: expand exits 2 on an unknown run, like skogai log show" 2 "$(publish expand nope >/dev/null; echo $?)"

# SessionEnd publishes its session, a session with no prompt is skipped, and
# an exported SKOGAI_LOG (the hub) never redirects the local log.
end() { jq -nc --arg s "$1" --arg cwd "$repo/src" '{session_id: $s, cwd: $cwd, hook_event_name: "SessionEnd"}'; }
row UserPromptSubmit $p '{"prompt": "second session"}' | jq -c '.session_id = "s2"' | hook UserPromptSubmit
end s2 | hook SessionEnd
end s3 | hook SessionEnd
check "hub: SessionEnd publishes a prompted session, skips an empty one" "s1 s1 s2 s2" \
  "$(jq -r .run "$hub" | paste -sd' ')"
check "hub: SessionEnd rows land in the local log, not the hub" "0 3" \
  "$(jq -s 'map(select(.event == "SessionEnd")) | length' "$hub") $(jq -s 'map(select(.event == "SessionEnd")) | length' "$log")"

exit $fail
