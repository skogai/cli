# skogai-events

A Claude Code plugin for acting upon hook events. Every event runs `skogai events hook <Event>`, every action is logged, and the status line shows the event being acted upon. What it does and why is in [FEATURES.md](FEATURES.md):

- **Event log:** one JSON row per event we act upon in `.skogai/logs/event.jsonl` at the git root.
- **Diff as handover:** on `Stop`, appends the turn (prompt, reply, tool uses) to `.skogai/logs/journal.md` at the git root. Optional git steps commit only that file (`commit_journal`), or run `git add -A`, `wt step commit` and `wt merge`.
- **Status line:** shows `hook: <event>` from the log's last row.

By default it logs every event and shows it in the status line; the journal, the state files and the git steps are off until switched on in the [settings](#settings).

## Installing it

```sh
/plugin marketplace add skogai/cli
/plugin install skogai-events@skogai
```

The plugin lives in [skogai/cli](https://github.com/skogai/cli) at `plugins/skogai-events/`, and the repo is its marketplace. It was `skogai/skogai-events` until 2026-12-12, and before that `skogai-core` in [skogai2/marketplace](https://github.com/skogai2/marketplace) until 0.11.1; that copy is left as it is for its current users.

## Running it

From a checkout of skogai/cli, in `plugins/skogai-events/`:

```sh
claude --plugin-dir .
```

The hooks run `skogai events hook`, so `skogai` 0.7.0 or later has to be on `PATH` (`git` too, and `wt` for its steps). In a checkout, put the debug build first: `PATH=$PWD/../../target/debug:$PATH`. Check the plugin without a session:

```sh
claude plugin validate .
```

Test the hook commands without a session (needs `jq` too):

```sh
tests/run.sh
```

Tail the log while you use Claude:

```sh
tail -f .skogai/logs/event.jsonl | jq -c '{event, action}'
```

## Publishing to the SkogAI hub

The event log is the detailed history of one worktree. `skogai events publish` sends a summary of a session to the SkogAI hub, `$SKOGAI_LOG` (`skogai env` shows it), with only a reference back to the detailed rows:

```sh
skogai events publish --goal "what the session was for"   # latest session in this worktree's log
skogai log runs                                            # the session is a run: started, ended, outcome
skogai events expand <run>                                 # the detailed rows behind it
```

A session is one hub run (`run` = `session_id`): a `start` row and an `end` row whose `input` has the goal, counts, and `ref: {log, session_id, from, to, rows}`. With `publish_on_end` on (the default), `SessionEnd` does this by itself. Without `--goal`, the goal is the session's first prompt; a real summary is next. Sessions with no prompt are not published.

## Settings

Mod settings (`userConfig` in `.claude-plugin/plugin.json`). Set them with `/plugin configure skogai-events@skogai` or in `/config`; they're stored under `pluginConfigs` in `~/.claude/settings.json`, so they apply to every project. Hooks read them from `CLAUDE_PLUGIN_OPTION_<KEY>` (in `src/cli/events/settings.rs`), the status-line module from `options`. Claude Code exports only the options you have set, so the defaults are repeated there; a test compares them with `plugin.json`. Run `/reload-plugins` after a change.

| Key | Default | What it does |
|---|---|---|
| `enabled` | `true` | Master switch. Off: nothing is logged, journaled, written or run |
| `events` | `*` | Hook events to log, space-separated; globs such as `Post*` work. The journal needs `UserPromptSubmit` and `PostToolUse*`. `MessageDisplay` writes a row per batch of streamed lines, so leave it out for a quieter log |
| `log_path` | `.skogai/logs/event.jsonl` | Event log, relative to the git root or absolute |
| `journal` | `false` | On `Stop`, append the turn to the journal. Only writes the file |
| `commit_journal` | `false` | With `journal` on, also commit the journal, and only that file, after every turn (not when it is gitignored). The commits hold prompts and replies, and the next push publishes them |
| `journal_path` | `.skogai/logs/journal.md` | Turn journal, relative to the git root or absolute |
| `write_state` | `false` | Write `git-diff`, `git-diff-cached` and `wt-step-diff` on `SessionStart`, `UserPromptSubmit` and `Stop` |
| `state_dir` | `.skogai/tmp` | Where the state files go |
| `status_line` | `true` | Show `hook: <event>` from the log's last row |
| `publish_on_end` | `true` | On `SessionEnd`, publish the session to the SkogAI hub (`skogai events publish`, see [above](#publishing-to-the-skogai-hub)) |
| `stage_on_stop` / `stage_on_prompt` | `false` | `git add -A` at turn end / on prompt submit |
| `commit_on_stop` / `commit_on_prompt` | `false` | `wt step commit`, skipped when the tree is clean |
| `merge_on_stop` / `merge_on_prompt` | `false` | `wt merge --no-remove` |

Loaded with `--plugin-dir`, the plugin has no configure dialog; set the values under `pluginConfigs["skogai-events@inline"].options` in `~/.claude/settings.json`.

## Files

```
.claude-plugin/plugin.json   manifest
hooks/hooks.json             generated: one `skogai events hook <Event>` per event, plus the status-line module
hooks/register.ts            the status-line mod: shows the log's last event
tests/run.sh                 runs the commands in hooks.json in a throwaway git repo
../../src/cli/events/        what the hooks do, in Rust
```

## Acting upon another event

Every event in the [hooks reference](https://code.claude.com/docs/en/hooks#hook-events) is logged, except the two listed under [event log](.skogai/features/event-log.md#left-out-on-purpose).

- **A new event:** add its name to `HOOK_EVENTS` in `src/cli/events/hook.rs` and run `mise run docs`, which rewrites `hooks.json`. `cargo test` fails when it is out of date.
- **Doing something on an event:** add it to `act` in the same file, and push a short description to `done` for the log.

## Config

[CONFIG.md](CONFIG.md) is the earlier design for reading settings through dash's `skogai config`. It is not wired in; the mod settings above replaced it.

## Learnings

See [LEARNINGS.md](LEARNINGS.md).
