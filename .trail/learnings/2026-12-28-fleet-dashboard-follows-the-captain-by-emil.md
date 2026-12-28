---
title: Fleet dashboard follows the captain by name and never saves live data
author: Emil
date: 2026-12-28
branch: master
cost: { minutes: 17, tokens: 270667 }
id: l-9bb88723
scope: repo
status: active
src: agent
touches:
  - src/cli/events/hook.rs
  - plugins/skogai-events/.skogai/features/event-log.md
  - plugins/skogai-events/tests/run.sh
  - CHANGELOG.md
  - tests/cli.rs
  - plugins/skogai-events/.claude-plugin/plugin.json
---

## Decided
- The captain is the skogai-orchestrator terminal and the crew are the terminals below it. Both are matched by name, because a relaunched terminal gets a new address.
- hc gives status; the skogai-events log gives tool events and turns. Log rows carry the terminal address so the two can be joined.
- Live data is shown on top of the saved fleet and never saved. A signed-in fleet is stored in a cloud database, and the live part holds prompts and replies.
- The page gets descriptions of commands, never the commands or their output, since those can hold secrets.

## Tried and ruled out
- Putting the terminal name in the log rows: hc exports only the address to a program.

## Watch out
- A live terminal with no status is a bare shell, not an idle agent. After a reboot the orchestrator can sit at an SSH key passphrase prompt while hc still lists it as live.
- Codex sessions write no skogai-events rows, so they have status but no journal.
- The machine's global git hook refuses commits to master in the CLI repo and refuses unknown commit identities. Work there goes through a branch and a PR, and test repos must ignore the global git config.

In the code: `terminal` in `src/cli/events/hook.rs` (skogai/cli 0.19.0, from `HC_TERMINAL_ID`); `src/live/` in skogai2/skogfleet; `~/.config/git/allowed-repos.conf`.
