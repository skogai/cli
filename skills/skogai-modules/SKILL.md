---
name: skogai-modules
description: Make, change, configure, test, sandbox or convert a skogai module, the argc script or folder behind a `skogai <name>` command. Use when adding a skogai command, turning a script or folder of verbs into a module, adding `@meta` tags or `@env` settings via `skogai config`, running `skogai module check`/`test`/`sandbox`, or fixing check findings.
---

# skogai modules

A module is an argc bash script discovered in a `commands/` (or `modules/`) directory across six named layers (nearest wins): `env` (`$SKOGAI_COMMANDS`), `local` (`$SKOGAI_LOCAL_DIR/commands`), `config` (`$SKOGAI_CONFIG_DIR/commands`), `system` (`$SKOGAI_SYSTEM_DIR/commands`), `path` (`$PATH`), and `shipped`. Its comment tags are its manifest: they define commands, settings, dependencies, help, validation, completion, and `effect`.

Two layouts are supported in `commands/` and `modules/`:

- **Single-file**: `<dir>/skogai-<name>` (executable). Optional data lives in sibling `<dir>/<name>/`.
- **Folder**: `<dir>/<name>/skogai-<name>` or `<dir>/<name>/argc.sh` (executable; `skogai-<name>` wins if both exist), keeping helpers, data, and `tests/<name>.bats` together.

Not a module: a command that forwards its arguments to another program's CLI (such as `skogai-hub` or `skogai-fj`), or one written in another language. Those keep their own parser and usage spec; see the `skogai` skill.

## Make one

```sh
# Single-file module in the current repo's .skogai/commands/
skogai module new <name> --layer local

# Folder module with starter tests/<name>.bats
skogai module new <name> --layer local --folder --command list,add

# Preview without writing
skogai module new <name> --layer local --dry-run

# Validate and test
skogai module check --strict <name>
skogai module test <name>
shellcheck <path-to-script>
```

Pick `--layer local` for a repo's own `.skogai/commands` (and `--layer config` or `--layer system` only when you intentionally want to write to the user/system layer). `check` also accepts a file path with a slash in it (`skogai module check ./.skogai/commands/skogai-<name>`), which is safe inside a worktree.

**No `.usage.kdl` sidecar is needed.** The Rust kernel translates argc modules to usage KDL live and caches the result by canonical path, mtime, and size under `${XDG_CACHE_HOME:-$HOME/.cache}/skogai/kdl/`. Run `skogai module kdl --write <name>` only if you need a pre-rendered sidecar for an environment without `argc`.

## The pattern

Source `$SKOGAI_LIB/module.sh` once and end the script with `skogai_exec "$0" "$@"` — no hand-written exit-code boilerplate.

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

# @cmd Print one note
# @meta effect read
# @flag --json $SKOGAI_JSON              Print JSON
# @arg name![`_choice_note`]             File name without .md
show() {
    local file
    file="$(skogai_data_dir)/$argc_name.md"
    [[ -f $file ]] || skogai_die 1 "missing note: $argc_name"
    if skogai_is_json; then
        jq -Rs --arg name "$argc_name" '{name: $name, body: .}' <"$file"
    else
        cat "$file"
    fi
}

# @cmd Write one note
# @meta effect write
# @flag --dry-run                        Preview without writing
# @arg name![`_valid_note_name`]         Note name
write() {
    local dest
    dest="$(skogai_data_dir)/$argc_name.md"
    [[ -z ${argc_dry_run:-} ]] || { cat; return; }
    skogai_atomic_write "$dest"
}

_choice_note() {
    find "$(skogai_data_dir)" -maxdepth 1 -name '*.md' -printf '%f\n' 2>/dev/null | sed 's/\.md$//' | sort
}

_valid_note_name() {
    skogai_valid_name "$argc_name"
}

skogai_exec "$0" "$@"
```

Because choices are validated, `show` needs no hand-written usage check and a bad name produces an error listing valid values.

### Tags reference

1. **Let the tags do it.** Never hand-write argument parsing, required checks, closed value sets, or usage errors.

   | Need | Tag |
   | --- | --- |
   | Required, optional, many | `name!`, `name`, `name*` |
   | Fixed values | `--level[low\|high]` |
   | Computed values, validated | `` name![`_choice_x`] `` |
   | Computed values, only suggested | `` --tag[?`_choice_x`] `` |
   | Default | `--limit=50` |
   | Flag on every command | `@meta inherit-flag-options`, with `@flag` above the first `@cmd` |
   | Version | `@meta version 0.1.0` |
   | Safety effect | `@meta effect read\|write\|destructive` on the module or each `@cmd` |
   | Tools it needs | `@meta require-tools jq,git`, checked by argc before running |
   | Secrets it needs | `@meta require-secrets API_KEY`, verified at runtime with `skogai_require_secrets API_KEY` |
   | Module dependencies | `@meta requires other-mod`, checked by `module check` and tested via their `tests/contract.bats` |
   | Health check | `@meta check <args>`, a quick read-only command of this module (without its name) that exits `0` when healthy |
   | Settings | `@env SKOGAI_<NAME>_<KEY>[=default\|[a\|b]]` (dashes in `<NAME>` become underscores) |

2. **Use `$SKOGAI_LIB/module.sh` helpers:**
   - `skogai_exec "$0" "$@"` — runs `argc --argc-eval`, converts argc exit `1` on rejected args and no-command help into exit `2` on stderr, and `eval`s the command.
   - `skogai_is_json` — true when `${argc_json:-}` or `${SKOGAI_JSON:-}` is `1` or `true`.
   - `skogai_die <code> <msg>` — prints `error: <msg>` (or `{"error":...,"code":N}` when `skogai_is_json`) to stderr and exits `<code>`.
   - `skogai_data_dir` — prints `${SKOGAI_MODULE_DIR:-<script dir>}` (`SKOGAI_MODULE` and `SKOGAI_MODULE_DIR` are injected by the kernel).
   - `skogai_atomic_write <dest>` — writes stdin atomically to `<dest>` (preserving mode or `0644`), exiting `4` via `skogai_die` on failure.
   - `skogai_valid_int <val> <min> <max> [suggestions...]` and `skogai_valid_name <val>` — dual-purpose argc choice-validators and predicates (silent/suggestions + `0` under `ARGC_COMPGEN`; prints `<val>` + `0` when valid, hint + `1` when invalid).
   - `skogai_require_secrets <VAR...>` — exits `1` with an actionable `mise x --secrets ...` hint if any secret env var is missing or empty.
3. **Validate by default.** Use `[?...]` only when unlisted values are legitimate (e.g. creating a new tag).
4. **Choice functions print plain values,** one per line, and nothing else to stdout. They run on every TAB and validation, so keep them read-only and fast. Add `<tab>description` only when the value does not speak for itself.
5. **Declare effects and follow the write convention.** Put `@meta effect read|write|destructive` on the module or every command. Write commands write when run and support `--dry-run` to preview — never add an `--apply` gate.
6. **Load inside commands, not at top level.** Top-level code also runs during `--help`, TAB completion, and rejected input. Put shared setup in functions called by commands and choice functions.
7. **Exit codes:** `0` ok / check verdict, `1` runtime error, `2` usage, `3` policy/`--strict` rejection, `4` IO/write failure. Data goes to stdout; diagnostics and JSON errors go to stderr.
8. **`install` is special:** `skogai update` runs `skogai <name> install` for every module that defines it, so it must be idempotent.

## Settings (`skogai config`)

Declare settings with `@env SKOGAI_<NAME>_<KEY>` and manage them via `skogai config`:

```sh
skogai config ls [module...]                        # active values + origin layer
skogai config get --show-origin SKOGAI_NOTES_FORMAT
skogai config set --layer local SKOGAI_NOTES_FORMAT=json
skogai config unset --layer local SKOGAI_NOTES_FORMAT
skogai config files                                 # local, config, system skogai.env paths
skogai config env                                   # export lines for resolved settings
```

The kernel loads `system`, `config`, and `local` `skogai.env` files automatically (nearest wins; caller env always wins) under a strict allowlist (`^SKOGAI_[A-Z0-9]+_[A-Z0-9_]+$`, blocking `PATH` and all core/reserved `SKOGAI_*` vars). Never use `@meta dotenv` on repo files.

## Test and sandbox

Run contract tests and module tests in an isolated `BATS_TEST_TMPDIR`:

```sh
skogai module test <name>                  # shared contract.bats + @meta requires contracts + tests/*.bats
skogai module test <name> --filter <regex>
```

Write module tests in `<dir>/<name>/tests/<name>.bats` (folder) or `<dir>/tests/<name>.bats` (single-file), loading `$SKOGAI_LIB/test/helper.bash`. It strips host `SKOGAI_*` env, creates isolated `system/`, `config/`, and `repo/.skogai/` git dirs, and provides `skogai`, `assert_status`, `assert_output_has`, `refute_output_has`, and `assert_file`.

For interactive or ad-hoc trials without touching the live hub, spin up a throwaway sandbox:

```sh
skogai module sandbox [dir]                # creates isolated system/, config/, repo/.skogai/ + <dir>/run
skogai module sandbox --shell bash [dir]
```

## Inspect, customize, and package

```sh
skogai module ls [--all] [--layer <layer>] [--effect <effect>] [--json]
skogai module show <name> [--json]         # full manifest, live settings, tools, secrets, requires, check
skogai module which <name>
skogai module env <name>                   # export lines for module env + resolved settings
skogai module add <name> --layer local     # copy shipped/lower-layer module locally (never overwrites modified files)
skogai module diff <name>                  # diff local/config override against lower layer
skogai module build <name> [dist]          # standalone zero-argc script + manpages
```

## Traps

- ``--x=80[`fn`]`` is read as a literal default. A default and computed choices cannot be combined; apply the default inside the function.
- A command named like a bash builtin (`read`, `test`, `printf`) or a program the script calls (`ls`) shadows it. Name the function `read_` or `ls_`; argc strips the trailing underscore for the CLI command name.
- argc 1.25 does not apply a flag's `$SKOGAI_JSON` binding automatically — use `skogai_is_json` rather than testing `$argc_json` alone. Global flags arrive as `SKOGAI_JSON`, `SKOGAI_QUIET`, `SKOGAI_VERBOSE`, and `SKOGAI_COLOR` (unset when off).
- Any line starting with `# @` is parsed as an argc tag, even inside a heredoc.
- `argc --argc-eval "$0"` fails after a `cd` when `$0` is relative, so never `cd` at the top level.
- Unset `argc_*` parameters stay unset: under `set -u` write `${argc_x:-}`. Arrays are safe as `"${argc_xs[@]}"`.
- `"${argc_dry_run:+--dry-run}"` passes an empty argument when unset (and shellharden quotes it). Forward optional flags via an array: `[[ -z ${argc_dry_run:-} ]] || flags+=(--dry-run)`.

When unsure what a tag does, run `argc --argc-eval <script> <args>` and inspect the generated bash.

## Convert an existing command

1. Keep existing tests green first; they define the contract.
2. Replace argument parsing and dispatch with argc tags, `source "${SKOGAI_LIB:?run via skogai}/module.sh"`, and `skogai_exec "$0" "$@"`. Move working logic over unchanged.
3. Choose single-file (`skogai-<name>`) for small scripts or folder (`<name>/skogai-<name>` + `<name>/tests/<name>.bats`) when helpers, data, or tests belong alongside the script.
4. Run `skogai module check --strict <name>` and `skogai module test <name>`, then delete obsolete hand-written parsing, manual exit-code boilerplate, and any stale `.usage.kdl` sidecar.
