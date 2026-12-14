# CLAUDE.md

Claude Code plugin `skogai-events`: every hook event runs `skogai events hook <Event>`, which logs a JSON row. It lives in skogai/cli at `plugins/skogai-events/` (moved from skogai/skogai-events on 2026-12-12, history kept) and is listed in this repo's marketplace, `.claude-plugin/marketplace.json` at the repo root. It was `plugins/skogai-core` in skogai2/marketplace until 0.11.1; that copy stays there for its current users and is not developed further. Where it is heading: workorder 0001 in skogai2/marketplace (`.skogai/workorders/0001-skogai-events.md`).

- @FEATURES.md
- The code is in `src/cli/events/`. `hooks/hooks.json` is generated from `HOOK_EVENTS` there by `mise run docs`; never hand-edit it.
- A hook must never exit 2 by accident, since that blocks the event. Every command in `hooks.json` ends in `|| exit 1`, because usage errors, and a `skogai` too old to know `events hook`, exit 2.
- Settings are mod settings (`userConfig` in `.claude-plugin/plugin.json`), read from `CLAUDE_PLUGIN_OPTION_<KEY>` by `src/cli/events/settings.rs` and from `options` by `hooks/register.ts`.
- Read `LEARNINGS.md` before touching `hooks/register.ts`.
- The hook reference is `docs/hooks.md` in skogai2/marketplace.

## Checking a change

- `tests/run.sh`: the commands in `hooks.json`, in a throwaway git repo, with the `skogai` on PATH (`mise run check` builds and uses the debug one). Needs `bash`, `jq`, `git`.
- `claude plugin validate .`
- `claude -p "reply with just OK" --plugin-dir .`: headless load check.

## Git

The repo's rules apply (`AGENTS.md` at the root): every change is a release, so bump `Cargo.toml` and add a `CHANGELOG.md` entry. Bump `version` in `.claude-plugin/plugin.json` too when the plugin changes.
