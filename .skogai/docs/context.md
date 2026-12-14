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
| `SKOGAI` (hub) | `$SKOGAI`, else nearest ancestor (inclusive) with the hub marker `.skogai/config/mise.toml`, else nearest ancestor with a `.skogai/` dir, else none |
| `SKOGAI_LOCAL_DIR` | `$SKOGAI_LOCAL_DIR` (relative is joined to git root, else cwd), else `<git root>/.skogai`, else `<cwd>/.skogai` if it exists, else `<hub>/.skogai`, else `<cwd>/.skogai` |
| `SKOGAI_CONFIG_DIR` | `$SKOGAI_CONFIG_DIR`, else `$XDG_CONFIG_HOME/skogai`, else `~/.config/skogai` |
| `SKOGAI_STATE_DIR` | `$SKOGAI_STATE_DIR`, else `$XDG_STATE_HOME/skogai`, else `~/.local/state/skogai` |
| `SKOGAI_SYSTEM_DIR` | `$SKOGAI_SYSTEM_DIR`, else `/etc/skogai` |
| commands dirs | every entry of `$SKOGAI_COMMANDS` (deduplicated), **then** `<local>/commands`, `<config>/commands`, `<system>/commands`. `SKOGAI_COMMANDS` adds to the defaults, it never replaces them |
| `SKOGAI_LOG` | `$SKOGAI_LOG`, else `<state>/run.jsonl` |
| `SKOGAI_AGENT` | `$SKOGAI_AGENT`, else none. There is no guess, because acting as the wrong agent is worse than a warning |
| repo | basename of the `origin` remote without `.git`, else the git root's directory name; lowercased. The only value that runs git |

`~` is `$HOME`, falling back to `$USERPROFILE` (Windows).

## Non-obvious consequences

- **The hub marker comes before the nearest `.skogai/`.** This repo has its own `.skogai/commands/`, so inside the vendored submodule `$hub/.skogai/src/cli` a plain `.skogai/` search would find the submodule. The marker finds the real hub. The `.skogai/` fallback is there only so that a hub missing its config still gets doctor's `mise_hub_config` warning.
- The local dir follows the git root, not the hub. In a submodule it is the submodule's `.skogai/`, which is how `skogai demo` works with no setup.
- `ValueSource::Flag` exists, but only `SKOGAI_JSON` can report it. No path has a flag yet.
- `skogai env` must stay an allowlist of keys. Never add "print every `SKOGAI_*` var" or anything from fnox.
