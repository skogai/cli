---
name: extensions
description: How skogai-<name> extensions are found, run and described for completion, and the rules a new extension source must follow.
level: L2
---

# Extensions

## Discovery ([`src/ext.rs`](../../src/ext.rs))

- Search order: the commands dirs from [context.md](context.md), then `PATH`. Dirs are canonicalised and visited once.
- A file counts if it is named `skogai-<name>`, `<name>` matches `^[a-z][a-z0-9-]*$`, and it is an executable regular file. On Windows `.exe`/`.cmd`/`.bat` are stripped and every file counts as executable.
- The first hit for a name is active, and later hits are reported as `shadowed_by` that path. A name in `RESERVED_COMMANDS` (built-ins plus `manpage` and `help`) is always `shadowed_by: "builtin"` and can never run.

## Running

`skogai <name> args…` reaches clap's `external_subcommand`, then `exec_external`:

- args after the name pass through untouched, and stdio is inherited,
- `SKOGAI_LOCAL_DIR`, `SKOGAI_CONFIG_DIR`, `SKOGAI_STATE_DIR` and `SKOGAI_SYSTEM_DIR` are set for the child if unset in the caller, and `SKOGAI` only if a hub was found. `SKOGAI_COMMANDS` and `SKOGAI_LOG` are not injected,
- the child's code is returned as is; death by signal becomes `128 + sig`,
- global flags given to skogai reach the child as env: `SKOGAI_JSON=1`, `SKOGAI_QUIET=1`, `SKOGAI_VERBOSE=<count>`, `SKOGAI_COLOR=always|never` (`never` also sets `NO_COLOR=1`). One that is off is unset, so a script only tests whether the variable is set. skogai reads the same variables itself, so a module that calls `skogai` passes them on.

## Describing ([`src/extspec.rs`](../../src/extspec.rs))

`skogai usage` ends with `mount run="skogai commands --usage"`. Completion runs that at TAB time, so extensions never enter the signed release spec. For each active extension the first source that parses as **exactly one** `cmd <name>` wins:

1. sidecar `skogai-<name>.usage.kdl` (static), next to the executable or next to the file it links to,
2. `#USAGE` lines in a text script (static; a NUL in the first 8 KiB means binary and skips this). What the script declares at its top level (examples, completers, outputs, exit codes) moves onto `cmd <name>`,
3. `skogai-<name> --usage` with stdin closed and a 2s timeout that kills its whole process group; stdout must exit 0,
4. bare `cmd <name>` with a pass-through `[ARGS]…`.

A spec that names another command, or more than one, falls through to the next source. That rule stops an extension from injecting commands under other names. Falling through is silent, because completion has to keep working, so `skogai doctor` reports a rejected sidecar or `#USAGE` header as `command_specs`.

All extensions are asked at once, so the slowest one sets the wait. The resolved specs feed `commands --usage` (the mount), `commands --json`, `usage --all` and `skogai help <name>`.

**Effect.** `commands --json` reports the worst effect in the extension's command tree, flags included, and leaves it out if any command in the tree says nothing. usage has no command-wide `effect` for a `#USAGE` script, so such an extension is always unknown; use a sidecar when agents should be able to run it without asking.

**Completers.** Top-level `complete` nodes of the mounting spec don't reach a mounted command. Put `complete` inside the `arg`. `skogai __complete runs --module <m>`, `outcomes`, `modules` and `commands` are there to be used from an extension's spec.

**Big specs.** Every active spec is read at every TAB on any `skogai` command, so a few thousand lines are felt everywhere. Keep the first level in the sidecar and give each subcommand a `mount run="skogai <name> __spec <sub>"`, which completion runs only below it; `skogai help` and `usage --all` run them all. Three traps:

- usage puts global flags typed before the mount after the *first word* of `run`, which here is `skogai`. Declare them per level instead.
- It looks for subcommands only until the first value, so `issue edit 1 labels --add` needs the subcommand, its flags and its values declared as the parent's as well.
- A `run` completer that prints nothing makes TAB offer file names; one that exits non-zero offers nothing.

The hub's `skogai-fj` does all of this, generated from another program's help.

## Modules ([`src/cli/module.rs`](../../src/cli/module.rs), [`src/argc.rs`](../../src/argc.rs))

A module is an extension made by `skogai module new`: one argc script that describes itself through a generated sidecar. How to write one is the [`skogai-modules` skill](../../skills/skogai-modules/SKILL.md), which ships with the release.

After changing a module's tags, run `skogai module kdl --write <name>`; `skogai module check` reports a sidecar that no longer matches. `check` and `kdl` only parse the script (`argc --argc-export`). TAB on an argument with a choice function goes usage → sidecar → `skogai __complete argc --module <name>` → argc, and does run that function.

## Templates are fixtures

`examples/commands/` holds one template per source (`greet` sidecar, `hello` `#USAGE`, `ping` `--usage`), and `tests/cli.rs` runs them. If you change a template, run the tests. `.skogai/commands/skogai-demo` is the live example for this repo, not a fixture.
