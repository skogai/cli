---
name: skogai
description: Discover and run SkogAI CLI commands (`skogai usage`, `skogai env`, `skogai doctor`, `skogai commands`, `skogai log`, and external `skogai-*` extensions). Use when inspecting a SkogAI environment, checking tool/path health, reading run logs, or invoking SkogAI subcommands.
---

# skogai

`skogai` is the single CLI entrypoint for SkogAI environments. Both humans and agents use the same binary and `usage` spec.

## Discover before guessing

Never guess flags or subcommands—query the binary directly:

```sh
skogai usage                  # KDL CLI spec (args, flags, env bindings, effect metadata)
skogai commands --json        # Built-ins and discovered external `skogai-<name>` commands
skogai env --json             # Resolved SkogAI paths and non-secret settings with source (`env` | `default`)
skogai doctor --json          # Path, tool, and extension health checks
```

## Global flags & stream discipline

- `--json` (or `SKOGAI_JSON=1`): emit structured JSON / compact JSONL on stdout.
- `-q, --quiet` / `-v, --verbose`: control diagnostic detail on stderr.
- `--color <auto|always|never>`: control ANSI color (respects `NO_COLOR`).
- **Streams never mix:** stdout carries data/JSON/JSONL only; diagnostics and warnings go to stderr.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success or structured check verdict ("rejection is a value") |
| `1` | Runtime or tool error |
| `2` | Usage error or invalid arguments |
| `3` | Policy rejection or `skogai doctor --strict` failure |
| `4` | I/O or apply failure |

External subcommands propagate their own exit codes unchanged.

## Built-in commands

- `skogai usage` — emit KDL usage spec (with `effect` annotations for read/write safety).
- `skogai env` — inspect resolved `SKOGAI`, `SKOGAI_LOCAL_DIR`, `SKOGAI_CONFIG_DIR`, `SKOGAI_STATE_DIR`, `SKOGAI_SYSTEM_DIR`, `SKOGAI_COMMANDS`, and `SKOGAI_LOG`.
- `skogai doctor [--strict]` — verify SkogAI paths, toolchain binaries (`mise`, `usage`, `fnox`, `git`), the hub's mise setup (`MISE_DEFAULT_CONFIG_FILENAME` set, `mise config ls` lists `.skogai/config/mise.toml`, mise >= hub `min_version`, hub tools installed), hub submodules checked out, the fnox age key (`~/.config/fnox/age.txt`, mode 600) and `fnox check` via `mise exec` (values never printed), mise active in the shell (or via the Claude Code `SessionStart` hook), `mise completion <shell> --tool skogai`, and discovered extensions. Exits `0` by default; pass `--strict` to exit `3` on required failures.
- `skogai commands` — list built-ins and discovered `skogai-<name>` executables (showing active path and shadowed copies).
- `skogai log runs [--log <path>] [--status <s>...] [--module <m>] [--limit <n>]` — read append-only JSONL run summaries (defaults to `$SKOGAI_STATE_DIR/run.jsonl`).
- `skogai log show <id> [--log <path>]` — inspect one run by exact ID or unique prefix.

## External `skogai-*` extensions

Running `skogai <name> [args...]` for a non-built-in command resolves executable `skogai-<name>` in precedence order:

1. Directories in `$SKOGAI_COMMANDS` (colon-separated) and layered `commands/` dirs (`$SKOGAI_LOCAL_DIR/commands`, `$SKOGAI_CONFIG_DIR/commands`, `$SKOGAI_SYSTEM_DIR/commands`), nearest wins.
2. `PATH`.

Built-ins always win over external commands. Before exec, `skogai` injects unset `SKOGAI_*` context path variables and preserves stdio and the child's exit code.

`skogai commands --usage` prints the KDL spec of every active extension (from a `skogai-<name>.usage.kdl` sidecar, the script's `#USAGE` header, `skogai-<name> --usage`, or a bare pass-through). Read it to learn an extension's flags, args and `effect` before invoking it.

## Secret boundary (`fnox`)

- `skogai env` only reports allowlisted paths and non-secret settings—never dump or store secrets in config files or run logs.
- Secrets are managed by `fnox` and injected per task/command via mise (`secrets = [...]` or `mise x --secrets KEY -- ...`).
