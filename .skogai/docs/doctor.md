---
name: doctor
description: Catalogue of skogai doctor checks, what gates each group, and the rules for adding a check. Read before changing src/cli/doctor*.
level: L2
---

# Doctor

Each check maps to one step of the hub's fresh-machine setup (`$hub/.skogai/docs/setup.md`). The Hub bootstrap milestone on `skogai/skogai` (issues #7 to #13) added them one step at a time.

## Rules every check follows

- **`fail` implies `required: true`, and `warn` implies `required: false`.** An `ok` check can have either value. A check that can't run because something it needs is missing (tool not on PATH, hub config not loaded) is a `warn` whose detail starts with `skipped:`. It is never a fail.
- The verdict is the worst status. `--strict` turns a `fail` verdict into exit `3`; otherwise doctor exits `0` with the verdict as data.
- The detail of a fail says how to fix it, in one line.
- A command whose output could hold a secret goes through `run_silent`, which discards stdout and stderr and keeps only the exit status. `fnox check` is the only one today.
- Every probe of the environment comes in through `MiseEnv` or `path_env` arguments, so `build_report` is testable with no real mise.

## Catalogue, in output order

| Group (category) | Checks | Runs when |
| --- | --- | --- |
| `path` | `hub_dir`, `local_dir`, `config_dir`, `state_dir`, `system_dir`, `log_file` | always. A missing dir is `ok` ("not created yet"); a file where a dir should be is a fail |
| `tool` | `git` (required), `mise`, `usage`, `fnox` | always; looked up on `PATH` |
| `mise` | `mise_hub_config`, `mise_config_env`, `mise_config_loaded`, `mise_version`, `mise_tools`, `skogai_version` (`warn` when a non-debug `skogai` that is not mise's comes first on PATH and differs from it) | a hub dir exists. With no `$hub/.skogai/config/mise.toml`, only one `mise_hub_config` warning |
| `git` | `submodules` | the hub has `.gitmodules` |
| `fnox` | `fnox_age_key` (`~/.config/fnox/age.txt`, mode 600), `fnox_secrets` (`mise exec -- fnox check` in the hub) | the hub has `fnox.toml`. `fnox_secrets` is skipped unless mise loads the hub config and the key passed |
| `shell` | `mise_activated`, `skogai_completions` (`mise completion <shell> --tool skogai`) | the hub has the mise config |
| `claude` | `claude_marketplace` (`warn` when `known_marketplaces.json` has no `skogai`), `claude_plugins` (`warn` when an installed skogai plugin has no `sourceCommand`, so Claude Code never updates it, or is another version than this skogai ships; only when one is installed) | `claude` is on PATH |
| `identity` | `agent` (`warn` when `SKOGAI_AGENT` is unset), `repo` | always; `repo` only inside a git repo |
| `commands` | `external_commands` (`warn` when anything is shadowed), `command_specs` (`warn` when a sidecar or `#USAGE` header is there but cannot be used; reads files, runs nothing) | always |

Facts that are not obvious from the code:

- `mise_config_env` also accepts `MISE_DEFAULT_CONFIG_FILENAME` set in a systemd `environment.d/*.conf` file (Linux), because that is how the hub sets it before mise starts.
- `mise_activated` accepts `MISE_SHELL` (from `mise activate`) or `__MISE_SESSION`/`__MISE_DIFF` (from `mise hook-env`, which the hub's Claude Code `SessionStart` hook runs). Under Claude Code (`CLAUDECODE` set) the fix text points at that hook.
- `skogai_version` reads the same `mise ls --current --json` as `mise_tools` and runs nothing else; it never looks up the latest release, so doctor stays offline. A debug build is always `ok`, because a checkout puts `target/debug` first on PATH on purpose.
- `claude_plugins` reads `installed_plugins.json` and runs nothing. A debug build skips the version comparison, because it ships the checkout's plugins. The fix stays `manual`: Claude Code asks a person to accept the marketplace command.
- `hub_dir` is required only when it came from `$SKOGAI`, because a wrong explicit setting is an error and a missing default is not.
- mise and fnox commands can't run in the cloud container (mise.run is blocked), so changes to them are tested with fake `mise` scripts in `tests/cli.rs`.

## `--fix`

`src/cli/doctor/fix.rs` plans one entry per check that is not `ok` (skipped ones are left out, their cause has its own entry), applies them in check order, then builds the report again. Statuses: `fixed`, `planned` (`--dry-run`), `manual`, `failed` (exit `4`).

| Check | Fix |
| --- | --- |
| `mise_config_env` | sets the variable in `environment.d/50-skogai-mise.conf`, keeping other lines. The check stays a fail until the next login, and `mise_tools` is skipped until then, so the entry says to run `--fix` again after it. `manual` when only that login is missing, or when another file sets a different value |
| `mise_tools` | `mise install` in the hub |
| `submodules` | `git submodule update --init` for the ones not checked out; never moves a checked-out one |
| `fnox_age_key` with a loose mode | `chmod 600`; never creates or copies a key |

- Everything else is `manual` and repeats the check's detail. Missing SkogAI dirs are `ok`, so nothing creates them.
- The programs a fix runs write to stderr; stdout is the report.
- In the spec, `doctor` has `effect=read` and the `--fix` flag raises it to `write`, so `skogai commands` lists it as `write`.

## Adding a check

Put the group in its own `src/cli/doctor/<group>.rs` with a `checks(…) -> Vec<CheckItem>` that returns nothing when its precondition is absent, and pure `evaluate_*` functions over captured stdout for the unit tests. Wire it into `build_report` in [`src/cli/doctor.rs`](../../src/cli/doctor.rs), and update the long help of `Doctor` in `src/cli/mod.rs`, then `mise run docs`.
