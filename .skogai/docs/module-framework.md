---
name: module-framework
description: How to write, configure, test, sandbox and package SkogAI argc modules on the Rust kernel, shipped stdlib and framework modules.
level: L2
---

# Module framework

SkogAI extensions written in bash use the **Stable Rust Kernel + argc Module Framework + Unix tools** stack ([decision](../knowledge/decisions/module-framework.md)):

| Layer | Lives | Owns |
| --- | --- | --- |
| **Rust kernel** (`skogai`) | `src/` | Context resolution, named discovery layers, `SKOGAI_*` injection, allowlisted `skogai.env` loading, cached live `argc -> KDL`, and core built-ins (`env`, `doctor`, `commands`, `help`, `usage`, `update`, `plugin`, `events`, `log`) |
| **Shipped stdlib** (`$SKOGAI_LIB`) | `lib/` | `module.sh` (module runtime helpers), `runtime.sh` (layer/discovery/config helpers), `effects.jq`, `argc-to-usage.jq`, and `test/{helper.bash,contract.bats}` |
| **Framework modules** | `modules/` (`shipped` layer) | `skogai-config` (settings across `skogai.env` layers) and `skogai-module` (scaffold, inspect, check, test, sandbox, add, diff, build, kdl) |

Non-bash programs and passthrough CLI wrappers (such as `skogai-hub` or `skogai-fj`) stay foreign extensions with their own parser and usage spec; see [extensions.md](extensions.md).

## Discovery layers and module layout

The kernel searches six named layers in order; **nearest wins**, and later hits are recorded as `shadowed_by`:

| Layer | Directory | Discovery shapes |
| --- | --- | --- |
| `env` | each entry in `$SKOGAI_COMMANDS` | single-file, folder |
| `local` | `$SKOGAI_LOCAL_DIR/commands` | single-file, folder |
| `config` | `$SKOGAI_CONFIG_DIR/commands` | single-file, folder |
| `system` | `$SKOGAI_SYSTEM_DIR/commands` | single-file, folder |
| `path` | each entry in `$PATH` | single-file (`skogai-<name>`) only |
| `shipped` | `<exe_dir>/modules` (dev fallback: `<CARGO_MANIFEST_DIR>/modules`) | single-file, folder |

A module name must match `^[a-z][a-z0-9-]*$` and must not collide with a kernel built-in (`RESERVED_COMMANDS`).

### Single-file vs folder modules

Both shapes are first-class in `commands/` and `modules/` directories:

- **Single-file**: `<dir>/skogai-<name>` (executable).
  - `SKOGAI_MODULE=<name>`
  - `SKOGAI_MODULE_DIR=<dir>/<name>` if a sibling `<name>/` directory exists, otherwise `<dir>`.
- **Folder**: `<dir>/<name>/skogai-<name>` or `<dir>/<name>/argc.sh` (executable; `skogai-<name>` wins if both exist).
  - `SKOGAI_MODULE=<name>`
  - `SKOGAI_MODULE_DIR=<dir>/<name>`
  - Keeps helpers, data files, and `tests/*.bats` together inside `<dir>/<name>/`.

### Minimal module skeleton

```bash
#!/usr/bin/env bash
# @describe Manage project notes
# @meta version 0.1.0
# @meta binname skogai notes
# @meta effect read
# @meta require-tools jq
# @meta check ls
# @env SKOGAI_NOTES_FORMAT[=plain|json]  Output format

# shellcheck disable=SC2154 # argc_* are assigned by argc
set -o pipefail
# shellcheck source=/dev/null
source "${SKOGAI_LIB:?run via skogai}/module.sh"

# @cmd List notes
# @meta effect read
# @flag --json $SKOGAI_JSON  Print JSON
ls_() {
    local dir
    dir="$(skogai_data_dir)"
    if skogai_is_json; then
        jq -n --arg dir "$dir" '{dir: $dir}'
    else
        printf '%s\n' "$dir"
    fi
}

skogai_exec "$0" "$@"
```

### Live cached `argc -> KDL`

Mandatory `.usage.kdl` sidecars are gone for argc modules. In [`src/extspec.rs`](../../src/extspec.rs), active externals resolve their usage spec in this order:

1. Sidecar `<exe>.usage.kdl` if present **and** at least as new as `<exe>` (or if `argc` is unavailable).
2. Live `argc --argc-export` → KDL translation for argc scripts, cached on disk by canonical path, mtime, and size under `${XDG_CACHE_HOME:-$HOME/.cache}/skogai/kdl/` (falls through cleanly if `argc` is missing).
3. `#USAGE` comment header in the script.
4. `<exe> --usage` (2s timeout).
5. Bare `cmd <name>` pass-through.

Generate a sidecar with `skogai module kdl --write <name>` only when distributing a module for environments without `argc`.

## Manifest protocol (`@meta` and `@env`)

An argc module's comment tags are its entire manifest — there is no separate manifest file to keep in sync.

| Tag | Scope | Purpose |
| --- | --- | --- |
| `@describe <text>` | module / `@cmd` | One-line summary (required on the module; used by help, completion, `module ls`) |
| `@meta version <semver>` | module | Module version reported by `skogai module show` |
| `@meta binname skogai <name>` | module | Display command name in help and generated manpages |
| `@meta effect <read\|write\|destructive>` | module / `@cmd` | Safety classification; agents use it to know whether a command mutates state |
| `@meta require-tools <a,b>` | module / `@cmd` | Required binaries on `PATH`, checked by argc at runtime and reported by `show`/`check` |
| `@meta require-secrets <VAR1,VAR2>` | module / `@cmd` | Secret env vars required by the module; reported by `show` and enforced via `skogai_require_secrets` |
| `@meta requires <mod1,mod2>` | module | Other SkogAI modules this module depends on; checked by `check`, and their `tests/contract.bats` run during `skogai module test` |
| `@meta check <args>` | module | Fast, read-only self-check invocation of this module (without its name) that exits `0` when healthy |
| `@meta inherit-flag-options` | module | Propagates top-level `@flag`/`@option` definitions to every `@cmd` |
| `@meta default-subcommand` | `@cmd` | Runs that subcommand when the module is invoked with no subcommand |
| `@env SKOGAI_<MOD>_<KEY>[=default\|[a\|b]]` | module / `@cmd` | Typed setting managed by `skogai config` and loaded from `skogai.env` |

## Configuration (`skogai.env` and allowlist)

Module settings live in plain `KEY=VALUE` files per layer:

| Layer | Path |
| --- | --- |
| `local` | `$SKOGAI_LOCAL_DIR/skogai.env` |
| `config` | `$SKOGAI_CONFIG_DIR/skogai.env` |
| `system` | `$SKOGAI_SYSTEM_DIR/skogai.env` |

**Precedence (highest to lowest):** caller environment → `local` → `config` → `system` → `@env` default → unset.

Before executing a module, the Rust kernel loads `system`, `config`, and `local` `skogai.env` files into the child environment without overwriting variables already set by the caller.

### Security allowlist

Both the Rust kernel and `lib/runtime.sh` (`skogai_config_key`) enforce the same allowlist on every key loaded from `skogai.env`:

- **Allowed**: keys matching `^SKOGAI_[A-Z0-9]+_[A-Z0-9_]+$` (and a module's own `@env` settings must use its prefix `SKOGAI_<MOD>_*`, where dashes become underscores).
- **Always blocked**: non-`SKOGAI_*` variables (such as `PATH`, `LD_PRELOAD`, `HOME`) and all core/reserved variables: `SKOGAI_LOCAL_DIR`, `SKOGAI_CONFIG_DIR`, `SKOGAI_STATE_DIR`, `SKOGAI_SYSTEM_DIR`, `SKOGAI_COMMANDS`, `SKOGAI_LOG`, `SKOGAI_JSON`, `SKOGAI_QUIET`, `SKOGAI_VERBOSE`, `SKOGAI_COLOR`, `SKOGAI_AGENT`, `SKOGAI_LIB`, `SKOGAI_MODULE`, `SKOGAI_MODULE_DIR`, and anything starting with `SKOGAI_ARGC_`.

Never use `@meta dotenv` on repo files: it bypasses this allowlist and lets a checked-out repo overwrite `PATH` or kernel variables.

### Injected environment

Every module run through `skogai <name>` receives:

- `SKOGAI_MODULE` — active module name
- `SKOGAI_MODULE_DIR` — module directory (`<dir>/<name>` for folder modules or sibling data dirs, else `<dir>`)
- `SKOGAI_LIB` — path to shipped `lib/`
- Context vars: `SKOGAI` (if inside a hub), `SKOGAI_LOCAL_DIR`, `SKOGAI_CONFIG_DIR`, `SKOGAI_STATE_DIR`, `SKOGAI_SYSTEM_DIR`
- Global flags (unset when off): `SKOGAI_JSON=1`, `SKOGAI_QUIET=1`, `SKOGAI_VERBOSE=<count>`, `SKOGAI_COLOR=always|never` (`never` also sets `NO_COLOR=1`)

## Stdlib API (`$SKOGAI_LIB`)

### `lib/module.sh`

Source once near the top of any argc module:

```bash
source "${SKOGAI_LIB:?run via skogai}/module.sh"
```

| Function | Signature | Behavior |
| --- | --- | --- |
| `skogai_exec` | `skogai_exec "$0" "$@"` | Runs `argc --argc-eval`, rewrites argc exit `1` on rejected args to exit `2`, sends no-command help (when subcommands exist and there is no `main`/default) to stderr with exit `2`, and `eval`s the parsed command |
| `skogai_is_json` | `skogai_is_json` | Returns `0` if `${argc_json:-}` or `${SKOGAI_JSON:-}` is `1` or `true`, else non-zero |
| `skogai_die` | `skogai_die <code> <msg>` | Prints `error: <msg>` to stderr — or compact JSON `{"error":...,"code":N}` to stderr when `skogai_is_json` is true — and exits `<code>` |
| `skogai_data_dir` | `skogai_data_dir` | Prints `${SKOGAI_MODULE_DIR:-<script dir>}` |
| `skogai_atomic_write` | `skogai_atomic_write <dest>` | Reads stdin into a temp file in `<dest>`'s directory, preserves existing file mode (or `0644`), atomically `mv`s into place, and calls `skogai_die 4` on IO failure |
| `skogai_valid_int` | `skogai_valid_int <val> <min> <max> [suggestions...]` | Works as both an argc choice-validator and a boolean predicate: under `ARGC_COMPGEN` prints `suggestions` and returns `0`; otherwise prints `<val>` and returns `0` when valid, or prints a hint and returns `1` |
| `skogai_valid_name` | `skogai_valid_name <val>` | Validates a module/command name against `^[a-z][a-z0-9-]*$` (both argc choice-validator and predicate: silent + `0` under `ARGC_COMPGEN`; prints `<val>` + `0` when valid, hint + `1` when invalid) |
| `skogai_require_secrets` | `skogai_require_secrets <VAR...>` | Verifies each named env var is set and non-empty; exits `1` with an actionable `mise x --secrets <VARS> -- skogai ...` hint if any are missing |

### `lib/runtime.sh`

Used by framework modules (`skogai-config`, `skogai-module`) and meta-modules that inspect other modules:

| Function | Behavior |
| --- | --- |
| `skogai_context` | Resolves and exports `SKOGAI`, `SKOGAI_LOCAL_DIR`, `SKOGAI_CONFIG_DIR`, `SKOGAI_STATE_DIR`, `SKOGAI_SYSTEM_DIR` matching `src/context.rs` |
| `skogai_layers` | Prints `layer<TAB>dir` for `env`, `local`, `config`, `system`, `path`, `shipped` (`${SKOGAI_LIB%/*}/modules`) |
| `skogai_modules [only_layer]` | Prints `name<TAB>layer<TAB>path<TAB>dir<TAB>shadowed_by` across both single-file and folder modules |
| `skogai_module_path <name> [layer]` | Resolves active module into `REPLY` (executable), `REPLY_DIR` (module dir), and `REPLY_LAYER` |
| `skogai_is_argc <file>` | Returns `0` when `<file>` invokes `--argc-eval` or `skogai_exec` |
| `skogai_config_file <local\|config\|system>` | Sets `REPLY` to that layer's `skogai.env` path |
| `skogai_config_key <key>` | Returns `0` if `<key>` passes the `skogai.env` security allowlist |
| `skogai_config_read <file>` | Prints allowlisted `KEY=VALUE` lines from `<file>` |
| `skogai_load_config` | Exports allowlisted `system`, `config`, `local` `skogai.env` layers without overwriting caller env |
| `skogai_complete` | Runs argc/usage completion for a module |

`lib/runtime.sh` also defines `SKOGAI_RESERVED` (kernel built-ins, excluding shipped `config` and `module`), `SKOGAI_EFFECTS` (`read write destructive`), and defaults `SKOGAI_LIB`. `lib/effects.jq` and `lib/argc-to-usage.jq` sit beside `runtime.sh` so framework modules have no dependency on `argc/`.

### Exit codes and write convention

- Exit codes: `0` ok / check verdict ("rejection is a value"), `1` runtime error, `2` usage/bad args, `3` policy/`--strict` rejection, `4` IO/write failure.
- Stdout carries data only; diagnostics and JSON error payloads go to stderr.
- **Write convention** ([write-commands-write-when-run](../knowledge/decisions/write-commands-write-when-run.md)): write commands write when run; pass `--dry-run` to preview. Do not add `--apply` gates.

## Testing and sandboxing (`bats`)

### Test harness (`lib/test/helper.bash`)

Module tests are `bats` files that load `$SKOGAI_LIB/test/helper.bash`:

- Runs each test in an isolated `BATS_TEST_TMPDIR` with its own git repository (`repo/.skogai/`), `config/`, and `system/` directories.
- Strips caller `SKOGAI_*` environment variables so host hub state cannot leak into tests, then re-exports `SKOGAI_TEST_COMMANDS` as `SKOGAI_COMMANDS` when set.
- Configured via `SKOGAI_TEST_MODULE`, `SKOGAI_TEST_HELPER`, `SKOGAI_BIN` (defaults to `skogai`), `SKOGAI_LIB` (defaults to parent of `helper.bash`), and optional `SKOGAI_TEST_COMMANDS`, `SKOGAI_TEST_MODULE_PATH`, `SKOGAI_TEST_MODULE_DIR` (set automatically by `skogai module test`).
- Provides `skogai` (wrapper wired to the isolated layers), `assert_status`, `assert_output_has`, `refute_output_has`, and `assert_file`.

### Contract tests (`lib/test/contract.bats`) and `@meta requires`

Every module tested via `skogai module test [module...] [--filter <regex>]` runs:

1. `$SKOGAI_LIB/test/contract.bats` — enforces the shared framework contract:
   - passes `skogai module check --strict`,
   - `--help` exits `0`,
   - unknown flag/command exits `2`,
   - declared `@env SKOGAI_<MOD>_*` defaults resolve via `skogai config`,
   - `@meta effect` is declared,
   - if `@meta check` is declared, it is valid.
2. `tests/contract.bats` of every module listed in `@meta requires` (when present).
3. The module's own tests: `<dir>/<name>/tests/*.bats` (folder modules) or `<dir>/tests/*.bats` (single-file modules).

### Throwaway sandbox (`skogai module sandbox`)

`skogai module sandbox [dir] [--shell bash|zsh|fish]` creates a throwaway isolated workspace containing `system/`, `config/`, `repo/.skogai/` (initialized git repo), a `.sandbox` safety marker (so it never clobbers a real directory), and a `<dir>/run` wrapper for running single commands inside that sandbox.

## Framework commands

### `skogai module`

| Subcommand | Key flags / args | Effect | Purpose |
| --- | --- | --- | --- |
| `ls` (default) | `--json`, `-a/--all`, `--layer`, `--effect` | `read` | List discovered modules with layer, shape (`file`/`folder`), kind (`argc`/`foreign`), effect, description, shadowed |
| `show <name>` | `--json` | `read` | Full manifest: path, layer, shape, version, effect, commands, live settings + origin, required tools + `PATH` status, `@meta require-secrets`, `@meta requires`, `@meta check` |
| `which <name>` | | `read` | Print active executable path |
| `env <name>` | | `read` | Print `export` lines for `SKOGAI_MODULE`, `SKOGAI_MODULE_DIR`, context dirs, and resolved `SKOGAI_<NAME>_*` vars |
| `new <name>` | `--layer`, `--effect`, `--command*,`, `--folder`, `--describe`, `--dry-run` | `write` | Scaffold a single-file or folder module (with `tests/<name>.bats` under `--folder`) using `$SKOGAI_LIB/module.sh` + `skogai_exec` |
| `check [module...]` | `--strict` (exit `3`), `--json` | `read` | Lint naming, executable bit, `bash -n`, `argc --argc-export`, `@describe`, `@meta effect`, `SKOGAI_<NAME>_*` prefix, `=default[\`fn\`]` trap, builtin shadowing, missing `require-tools` / `@meta requires`, and optional `shellcheck` |
| `test [module...]` | `--filter <regex>` | `read` | Run shared `contract.bats`, required modules' `tests/contract.bats`, and module `tests/*.bats` in isolated `bats` |
| `sandbox [dir]` | `--shell[bash\|zsh\|fish]` | `write` | Create an isolated throwaway sandbox with `<dir>/run` |
| `add <name\|path>` | `--layer[=local\|config]`, `--dry-run` | `write` | Copy a shipped/lower-layer module into `local`/`config` without overwriting modified files (`add`/`same`/`keep`) |
| `diff <name>` | | `read` | Unified `diff -u` of a `local`/`config` override against its shipped/lower-layer counterpart |
| `build <module> [dir=dist]` | | `write` | Package a standalone zero-argc binary (`argc --argc-build`) and manpages (`argc --argc-mangen`) |
| `kdl [module...]` | `--all`, `--write` | `read` | On-demand KDL export via `lib/argc-to-usage.jq` |

### `skogai config`

| Subcommand | Key flags / args | Effect | Purpose |
| --- | --- | --- | --- |
| `ls` (default) | `--json`, `[module]...` | `read` | List declared `@env SKOGAI_<MOD>_*` settings, active values, and origin layer |
| `get <key>` | `--show-origin` | `read` | Print one resolved setting (exits `1` if unset) |
| `set <KEY=VALUE>...` | `--layer[=local\|config\|system]`, `--dry-run` | `write` | Validate choices and write settings atomically to `skogai.env` (with `KEY=VALUE` TAB completion) |
| `unset <key>...` | `--layer[=local\|config\|system]`, `--dry-run` | `write` | Remove settings atomically from `skogai.env` |
| `files` | | `read` | Show `local`, `config`, and `system` `skogai.env` paths and presence |
| `env` | | `read` | Print `export KEY=...` lines for resolved settings |
