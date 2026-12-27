# skogai, the argc edition

The same CLI as `src/`, written as [argc](https://github.com/sigoden/argc) scripts, to see how far argc's comment tags carry completion, validation and modules. It is a prototype next to the Rust binary, not a replacement: nothing here is in a release. **Frozen since 2026-12-24:** `skogai module new`, `check` and `kdl` are in the Rust binary now, and it has built-ins this one lacks (`two-module-styles-and-skogai-module-is-built-in`, since replaced by `modules-are-argc-scripts`). What came out of putting the two side by side is in [usage-vs-argc.md](../.skogai/docs/usage-vs-argc.md).

## Try it

Needs `argc`, `jq` and bash 5; `usage` only for the comparison and for extensions that ship a usage spec.

```sh
cd argc
argc shell zsh          # or bash, fish: a shell with this skogai on PATH and TAB wired up
skogai ⇥
skogai doctor --category path,⇥
skogai log show ⇥
skogai config set ⇥
skogai +shipped ⇥
```

`argc shell` installs nothing. To keep it, put `argc/bin` first on `PATH` and add `source <(argc --argc-completions zsh skogai)` to your shell's startup file. In zsh with `mise activate`, and the released `skogai` installed through mise, also add the line below: mise binds its own completion for `skogai` at the first prompt, after `.zshrc` has run.

```sh
_skogai_argc() { compdef _argc_completer skogai; }; precmd_functions+=(_skogai_argc)
```

`argc` alone in this directory runs lint, every suite and the comparison side by side. `argc ⇥` lists the other tasks.

## Layout

| Path | What |
| --- | --- |
| `bin/skogai` | Launcher and the one completion entry point |
| `core/skogai` | Built-ins: `env`, `doctor`, `commands`, `log`, `usage`, `help` |
| `modules/skogai-*` | Shipped modules: `module`, `config` |
| `lib/` | Context and config shared by all of them, and the two translators between argc and usage |
| `compare/` | One CLI described to both engines, the probes, and [RESULTS.md](compare/RESULTS.md) |
| `Argcfile.sh` | The tasks |

## A module is one argc script

`skogai-<name>`, executable, in a `commands/` directory. Its tags are its manifest; there is no second file and nothing to register.

```bash
#!/usr/bin/env bash
# @describe Says hello
# @meta effect read
# @meta require-tools git
# @env SKOGAI_GREETER_STYLE[=plain|loud]   How to say it

# @cmd Greet someone
# @arg who![`_choice_who`]
hello() { echo "hello $argc_who"; }

_choice_who() { git log --format=%an | sort -u; }

eval "$(argc --argc-eval "$0" "$@")"
```

| A module needs | It writes | What reads it |
| --- | --- | --- |
| a description, a version | `@describe`, `@meta version` | `skogai --help`, `skogai module show` |
| tools | `@meta require-tools` | argc, before the module runs; `module check`, `doctor` |
| settings | `@env SKOGAI_<NAME>_*` with default and choices | argc validates them on every run; `skogai config` lists, completes and sets them |
| to say what it changes | `@meta effect read\|write\|destructive`, per module or per command | `module ls --effect`, the usage spec |
| commands, arguments, TAB | `@cmd`, `@option`, `@arg`, choice functions | argc |

`skogai module new <name>` writes one, `module check` finds the mistakes argc accepts silently, `module build` makes it a script that runs without argc and renders its man page.

**Layers.** The nearest module wins: `$SKOGAI_COMMANDS`, the local, config and system `commands/` dirs, `PATH`, then the shipped ones. `skogai +system hello` looks in one layer only. Completion follows the directory you are in.

**Settings.** `skogai config set` writes `skogai.env` in the local, config or system dir. The environment beats local, local beats config, config beats system. Only keys of the form `SKOGAI_<MODULE>_<KEY>` are read, so a repo's file cannot set `PATH` or move a commands dir.

**Other languages.** An extension that is not an argc script runs as it is. If it has a usage spec (a sidecar, `#USAGE` comments or `--usage`), the spec is translated to tags and completes here too. The other way, `skogai module kdl --write <name>` writes the sidecar the Rust `skogai` reads.

**Trust.** TAB at the top level only reads tags. `skogai help` never runs a module. TAB inside a module runs that module's choice functions, so completing a module from a repo runs code from that repo, as running it would.

## Differences from the Rust CLI

`tests/parity.bats` compares the two on the same inputs. Known differences:

- `doctor` has the path, tool and command checks, and an argc check. The mise, git, fnox, shell and broken-spec checks are not ported.
- `env` has no `SKOGAI_AGENT` and `repo` lines, so its parity tests fail against 0.6 and later. `events`, `plugin`, `update` and `smallhours` are missing.
- `skogai` without a command prints help and exits 0; the Rust CLI exits 2.
- `commands --json` has no `spec` field: every active command is described by argc tags here. `usage` has no `--all`, because its spec never mounts anything, and no output schemas, which argc has no tag for.
- `skogai.env` is loaded by this launcher only. A module run by the Rust `skogai` sees the environment and its own defaults.
- The launcher exports a bash function named `argc` that turns argc's exit 1 for a rejected command line into 2, and sends `--help` to stdout. Bash scripts started by a module inherit it.
- The launcher keeps a directory of links per set of modules in `~/.cache/skogai/argc/`; it can be deleted at any time.
- Linux and macOS only, and tested on Linux only. CI does not run these tests.
