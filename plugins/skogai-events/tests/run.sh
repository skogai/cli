#!/usr/bin/env bash
# Tests the scripts without a Claude session: writes sample hook rows with
# append-json.sh into a throwaway git repo, runs Stop.sh, and checks the log,
# the journal entry and what got staged. Usage: tests/run.sh
set -euo pipefail

scripts=$(cd "$(dirname "$0")/../scripts" && pwd)
repo=$(mktemp -d)
trap 'rm -rf "$repo"' EXIT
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

p=11111111-aaaa-bbbb-cccc-000000000000
other=22222222-aaaa-bbbb-cccc-000000000000

# Defaults, with no mod settings set: every event is logged, and nothing else
# happens (no journal, no state files, nothing staged or committed).
row UserPromptSubmit $p '{"prompt": "default"}' | "$scripts/events/UserPromptSubmit.sh"
row Stop $p '{"last_assistant_message": "x"}' | "$scripts/events/Stop.sh"
check "defaults: log only, nothing journaled, written or staged" \
  "logs event.jsonl|UserPromptSubmit Stop|" \
  "$(ls -A "$repo/.skogai") $(ls -A "$repo/.skogai/logs")|$(jq -r .event "$repo/.skogai/logs/event.jsonl" | paste -sd' ')|$(git -C "$repo" diff --cached --name-only)"
rm -rf "$repo/.skogai"

# Mod settings as Claude Code exports them.
export CLAUDE_PLUGIN_OPTION_ENABLED=true CLAUDE_PLUGIN_OPTION_JOURNAL=true \
  CLAUDE_PLUGIN_OPTION_WRITE_STATE=true

row UserPromptSubmit $other '{"prompt": "an older turn"}' | "$scripts/append-json.sh"
row UserPromptSubmit $p '{"prompt": "hello\n\nsecond line\n"}' | "$scripts/append-json.sh"
row PostToolUse $p '{"tool_name": "Bash", "tool_input": {"command": "echo hi\necho more"}}' | "$scripts/append-json.sh"
row PostToolUse $p '{"tool_name": "Bash", "tool_input": {"command": "ls"}, "agent_id": "sub1"}' | "$scripts/append-json.sh"
row PostToolUseFailure $p "{\"tool_name\": \"Read\", \"tool_input\": {\"file_path\": \"$repo/src/a.txt\"}}" | "$scripts/append-json.sh"
row PostToolUse $other '{"tool_name": "Bash", "tool_input": {"command": "not this turn"}}' | "$scripts/append-json.sh"
row Stop $p '{"last_assistant_message": "done"}' | CLAUDE_PLUGIN_OPTION_STAGE_ON_STOP=true "$scripts/events/Stop.sh"

log="$repo/.skogai/logs/event.jsonl"
check "log is at the git root, one row per event" \
  "UserPromptSubmit UserPromptSubmit PostToolUse PostToolUse PostToolUseFailure PostToolUse Stop" \
  "$(jq -r .event "$log" | paste -sd' ')"
check "only Stop has an action" "journal entry, committed journal, git add -A, wrote state" "$(jq -r '.action // empty' "$log")"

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
CLAUDE_PLUGIN_OPTION_EVENTS='Post*' CLAUDE_PLUGIN_OPTION_LOG_PATH=other.jsonl \
  bash -c 'row() { jq -nc --arg e "$1" --arg cwd "$2" "{cwd: \$cwd, hook_event_name: \$e}"; }
    row PreToolUse "$1" | "$0/append-json.sh"
    row PostToolUse "$1" | "$0/append-json.sh" ran' "$scripts" "$repo/src"
check "settings: only listed events, at log_path" "PostToolUse ran" \
  "$(jq -r '"\(.event) \(.action)"' "$repo/other.jsonl")"

# journal off: no entry, nothing committed.
commits=$(git -C "$repo" rev-list --count HEAD)
row Stop $p '{"last_assistant_message": "x"}' | CLAUDE_PLUGIN_OPTION_JOURNAL=false "$scripts/events/Stop.sh"
check "settings: journal off writes and commits nothing" "1 $commits" \
  "$(grep -c '^## ' "$repo/.skogai/logs/journal.md") $(git -C "$repo" rev-list --count HEAD)"

# enabled off: nothing at all.
before=$(wc -l <"$log")
CLAUDE_PLUGIN_OPTION_ENABLED=false "$scripts/events/UserPromptSubmit.sh" <<<"$(row UserPromptSubmit $p)"
CLAUDE_PLUGIN_OPTION_ENABLED=false "$scripts/events/Stop.sh" <<<"$(row Stop $p '{"last_assistant_message": "x"}')"
check "settings: enabled false logs and journals nothing" "$before 1" \
  "$(wc -l <"$log") $(grep -c '^## ' "$repo/.skogai/logs/journal.md")"

# hooks.json must be what the generator writes, and every script must log its row.
check "hooks.json matches generate-hooks-json.sh" 0 \
  "$("$scripts/generate-hooks-json.sh" --check >/dev/null 2>&1; echo $?)"
events=$(jq -r '.hooks | keys[]' "$scripts/../hooks/hooks.json" | sort)
: >"$log"
for event in $events; do
  row "$event" $p | "$scripts/events/$event.sh" >/dev/null
done
check "every event script logs its event" "$events" "$(jq -r .event "$log" | sort)"

# A failed log write must not exit 2, which would block the event.
check "a failed log write exits 1, never 2" 1 \
  "$(row PreModelSwitch $p | CLAUDE_PLUGIN_OPTION_LOG_PATH=/dev/full "$scripts/events/PreModelSwitch.sh" 2>/dev/null; echo $?)"

# skogai events: a session goes to the hub as start + end with a reference,
# once, and expand follows the reference back to the detailed rows.
hub="$repo/hub.jsonl"
publish() { (cd "$repo/src" && SKOGAI_LOG=$hub SKOGAI_LOCAL_DIR= "$scripts/../cli/skogai-events" "$@" 2>/dev/null); }
publish publish --goal "test goal"
check "hub: start and end row for the session, with a reference" \
  "start end|s1|test goal|$(wc -l <"$log")" \
  "$(jq -r .event "$hub" | paste -sd' ')|$(jq -r 'select(.event == "end") | .run' "$hub")|$(jq -r 'select(.event == "end") | .input.goal' "$hub")|$(jq -r 'select(.event == "end") | .input.ref.rows' "$hub")"
check "hub: a session is published once" "1 2" "$(publish publish; echo $?) $(wc -l <"$hub")"
check "hub: expand returns the detailed rows" "$(wc -l <"$log")" "$(publish expand s1 | wc -l)"
check "hub: expand exits 2 on an unknown run, like skogai log show" 2 "$(publish expand nope >/dev/null; echo $?)"
# Without flock (macOS), publish still writes, unlocked.
nolock=$(mktemp -d)
for t in bash jq git cat dirname mkdir readlink tr uuidgen; do
  p_=$(command -v "$t" 2>/dev/null) && ln -s "$p_" "$nolock/$t"
done
check "hub: publish works without flock" "2" \
  "$(cd "$repo/src" && PATH=$nolock SKOGAI_LOG=$repo/hub-nolock.jsonl SKOGAI_LOCAL_DIR= "$scripts/../cli/skogai-events" publish --session s1 2>/dev/null; wc -l <"$repo/hub-nolock.jsonl")"
rm -rf "$nolock"

# SessionEnd publishes its session, a session with no prompt is skipped, and
# an exported SKOGAI_LOG (the hub) never redirects the local log.
end() { jq -nc --arg s "$1" --arg cwd "$repo/src" '{session_id: $s, cwd: $cwd, hook_event_name: "SessionEnd"}'; }
row UserPromptSubmit $p '{"prompt": "second session"}' | jq -c '.session_id = "s2"' | "$scripts/append-json.sh"
end s2 | SKOGAI_LOG=$hub "$scripts/events/SessionEnd.sh"
end s3 | SKOGAI_LOG=$hub "$scripts/events/SessionEnd.sh"
check "hub: SessionEnd publishes a prompted session, skips an empty one" "s1 s1 s2 s2" \
  "$(jq -r .run "$hub" | paste -sd' ')"
check "hub: SessionEnd rows land in the local log, not the hub" "0 3" \
  "$(jq -s 'map(select(.event == "SessionEnd")) | length' "$hub") $(jq -s 'map(select(.event == "SessionEnd")) | length' "$log")"

exit $fail
