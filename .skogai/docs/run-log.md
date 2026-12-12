---
name: run-log
description: The run.jsonl contract that skogai log reads, written by skogai-runner and skogai-events. Read before changing src/cli/log.rs.
level: L2
---

# Run log contract

`skogai log` is a **read-only** reader. It never creates the file or its directory. With a missing file, `log runs` prints nothing and exits `0`, and `log show <run>` reports an unknown run and exits `2`. There are two writers. `skogai-runner` lives outside this repo, and the output shape was ported from its `tests/log.bats`, so treat it as an external contract: change it only together with the runner. `skogai events publish` (`plugins/skogai-events/cli/skogai-events`) writes one run per Claude session: a `start` row and an `end` row with `module: "skogai-events"`, `outcome`, `input.verdict`, and `input.ref` pointing back at the worktree's detailed log; `plugins/skogai-events/tests/run.sh` checks it. Its `expand` follows `log show` and exits `2` on an unknown or ambiguous run.

## Input

One JSON object per line. A line counts if it is an object with a string `run`; any other line is skipped, and the count goes to stderr as `skipped N unreadable lines: <path>`. The fields that are read:

- first event of a run: `module`, `revision`, `ts` (→ `started`)
- last event with `"event": "end"`: `ts` (→ `ended`), `outcome`, `input.verdict`, `input.changed[]`

## `log runs`

One compact JSON object per run, in first-seen order, always JSONL whatever `--json` says. Keys come in exactly this order: `run`, `module`, `revision`, `started`, `ended`, `outcome`, `verdict`, `changed`.

- `--status X` (repeatable) matches `outcome`. A run with no end event matches `interrupted` (or `null`).
- `--module M` filters on the first event's module, and `--limit N` keeps the **last** N after filtering.

## `log show <run>`

Prints each JSON line of one run with its contents unchanged, each followed by an LF (original line endings are not kept). `<run>` is a full ID or a unique prefix. An unknown ID, an ambiguous prefix and an unreadable log all exit `2` (usage), not `4`; this follows the runner, and `tests/cli.rs` asserts it.

Path: `--log FILE`, else `$SKOGAI_LOG`, else `$SKOGAI_STATE_DIR/run.jsonl`.
