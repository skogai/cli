---
name: context
description: Exact rules for resolving SKOGAI, the local/config/state/system dirs, commands dirs and the log path. Read before changing src/context.rs or env output.
level: L2
---

# Context resolution

[`src/context.rs`](../../src/context.rs) `SkogaiContext::discover_with(cwd, get_env)`. The env lookup is injected so tests never touch the real environment. An empty env var counts as unset everywhere.

| Value | First match wins |
| --- | --- |
| git root | nearest ancestor of cwd (inclusive) with a `.git` **file or dir**, so inside a submodule it is the submodule |
| `SKOGAI` (hub) | `$SKOGAI`, else nearest ancestor (inclusive) with a `.skogai/` dir, else none |
| `SKOGAI_LOCAL_DIR` | `$SKOGAI_LOCAL_DIR` (relative is joined to git root, else cwd), else `<git root>/.skogai`, else `<cwd>/.skogai` if it exists, else `<hub>/.skogai`, else `<cwd>/.skogai` |
| `SKOGAI_CONFIG_DIR` | `$SKOGAI_CONFIG_DIR`, else `$XDG_CONFIG_HOME/skogai`, else `~/.config/skogai` |
| `SKOGAI_STATE_DIR` | `$SKOGAI_STATE_DIR`, else `$XDG_STATE_HOME/skogai`, else `~/.local/state/skogai` |
| `SKOGAI_SYSTEM_DIR` | `$SKOGAI_SYSTEM_DIR`, else `/etc/skogai` |
| commands dirs | every entry of `$SKOGAI_COMMANDS` (deduplicated), **then** `<local>/commands`, `<config>/commands`, `<system>/commands`. `SKOGAI_COMMANDS` adds to the defaults, it never replaces them |
| `SKOGAI_LOG` | `$SKOGAI_LOG`, else `<state>/run.jsonl` |

`~` is `$HOME`, falling back to `$USERPROFILE` (Windows).

## Non-obvious consequences

- **Any `.skogai/` dir looks like a hub.** This repo has `.skogai/commands/`, so inside the vendored submodule `$hub/.skogai/src/cli` the hub resolves to the submodule itself unless `SKOGAI` is set. This is a known bug, listed in [FEATURES.md](../../FEATURES.md).
- The local dir follows the git root, not the hub. In a submodule it is the submodule's `.skogai/`, which is how `skogai demo` works with no setup.
- `ValueSource::Flag` exists, but only `SKOGAI_JSON` can report it. No path has a flag yet.
- `skogai env` must stay an allowlist of keys. Never add "print every `SKOGAI_*` var" or anything from fnox.
