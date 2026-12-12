#!/usr/bin/env bash
# SessionEnd: log it, then, if `publish_on_end` is on (the default), publish
# the session to the SkogAI hub with cli/skogai-events: a start and an end row
# with a reference back to this worktree's log. A failed publish is swallowed:
# it must never turn into a hook error, let alone exit 2.
set -euo pipefail
. "$(dirname "$0")/../guard.sh"

here=$(dirname "$0")
input=$(cat)
"$here/../append-json.sh" <<<"$input"

[[ ${CLAUDE_PLUGIN_OPTION_PUBLISH_ON_END:-true} == true ]] || exit 0
IFS=$'\x1f' read -r session cwd < <(jq -r '[.session_id // "", .cwd // ""] | join("\u001f")' <<<"$input")
[[ -n $session ]] || exit 0
cwd=${cwd:-$PWD}
root=$(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null || echo "$cwd")
. "$here/../settings.sh"
(cd "$root" && SKOGAI_EVENTS_LOG=$SKOGAI_EVENTS_LOG "$here/../../cli/skogai-events" publish --session "$session") >/dev/null 2>&1 || true
