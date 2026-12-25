---
name: usage-vs-argc
description: What argc and usage can each do for completion, validation and modules, probed on the same CLI, and which one fits which part of skogai.
level: L2
---

# usage vs argc

Based on two things: the same small CLI described to both engines and probed ([RESULTS.md](../../argc/compare/RESULTS.md), regenerate with `argc/compare/run --write`), and `skogai` itself rebuilt on argc ([`argc/`](../../argc/README.md)). argc 1.25.0, usage 7.6.0.

## In short

- **They are different kinds of tool.** usage is a spec: any language can carry it, and docs, man pages, completions and agent metadata come out. argc is a bash argument parser whose comments happen to be a spec.
- **At the prompt, argc does more.** It completes inside a word and checks computed choices against the rest of the line.
- **As a contract, usage does more.** Conflicts, effects, output schemas, exit codes, hidden commands, examples and generated docs have no argc counterpart.
- **Speed does not decide it.** Both engines answer in a few milliseconds. What costs time is what the CLI does around them.
- **They combine.** A bash module can be an argc script and reach the Rust `skogai` through a generated `.usage.kdl` sidecar (`skogai module kdl --write`), with its dynamic completion intact.

## What only argc does

| Feature | Syntax | Used in |
| --- | --- | --- |
| Complete inside a delimited list, dropping what is there | `--category*,[path\|tool]` | `doctor --category path,⇥` |
| `key=` without a trailing space, then that key's values | a choice function that prints `key=\0` | `config set ⇥` |
| Options with a prefix, such as `-Dkey=value` | `@option -D-*` | `compare/tour` |
| Computed choices that validate, seeing the rest of the line | ``[`fn`]`` reading `argc_*` | `config get`, `module show` |
| Paths completed relative to another option | `__argc_cd=` from a choice function | `compare/tour` |
| `+toolchain` symbols | ``@meta symbol +layer[`fn`]`` | `skogai +system …` |
| Default subcommand at any level | `@meta default-subcommand` | `log`, `module`, `config` |
| Run several commands side by side | `argc --argc-parallel` | `Argcfile.sh check` |
| One file that runs without argc | `argc --argc-build` | `skogai module build` |

## What only usage does

| Feature | Syntax |
| --- | --- |
| Options that exclude or require each other | `conflicts`, `required_if` |
| Rules as expressions, with their own message | `validate="value matches '…'"`, `validate_error` |
| What a command changes and prints, its exit codes, examples | `effect`, `output` with a JSON Schema, `exit_code`, `example` |
| Commands that work but are not shown | `hide=#true` |
| Subcommands that come from running a command | `mount run="…"` |
| Markdown docs, spec diff, `lint`, `explain`, MCP server | `usage generate`, `usage lint`, … |
| Any language, and a spec embedded in a binary | `usage-lib`, clap integration |

Both do static choices, dynamic completion with descriptions, defaults, environment fallbacks, required and variadic arguments, aliases, file type filters and man pages.

## argc traps

Each was hit while building the argc edition. `skogai module check` reports the ones marked ✔, and an exit 1 that is not turned into 2.

- A rejected command line exits 1 and `--help` goes to stderr, both fixed in argc's code. The launcher rewrites them.
- ``--x=80[`fn`]`` is taken as a literal default; a default and computed choices cannot be combined. ✔
- A recipe named `test`, `read` or `printf` replaces the builtin inside the script. Name it `read_`; argc drops the underscore. ✔
- Any line starting with `# @` is a tag, also in prose and in a heredoc.
- Hooks run around choice functions too. What they print to stdout becomes a candidate, or an allowed value.
- Unset parameters stay unset, arrays included, so `set -u` breaks scripts.
- `argc --argc-eval "$0"` after a `cd` fails when `$0` is relative.
- `@meta dotenv` lets the file set any variable. Do not use it on files that come with a repo.
- External subcommands are found only next to the main script, must be bash, and do not get the parent's options or hooks.
- They are also found below the first level. With a `skogai-config` beside it, `skogai help config` and `skogai --help config` **run** `skogai-config`. The launcher starts built-ins from a directory without modules for this reason.
- Symbols are completed but not validated.

## usage traps

- Inside `--label a,⇥` and `-Dkey=⇥` there are no useful candidates; only whole words complete.
- `complete run=` suggests and never validates. `choices run=` validates but cannot see the rest of the line.
- An argument without a completer falls back to file names. Say `complete type="none"` where files make no sense, as `log runs --limit` does.
- A completer set on a command is not used for its subcommands, not even for a global flag. `--log` completed `.jsonl` files on `skogai log` and everything on `skogai log show` until 0.5.1.
- A `mount` runs on every TAB, so its command is most of what a TAB costs: about 35 ms for `skogai commands --usage` here, against 2 to 6 ms for either engine.

## Which to use where

| Part | Use | Why |
| --- | --- | --- |
| The `skogai` binary | clap and `usage-lib`, as now | One definition, effects, exit codes, docs, signed binary |
| An extension written in bash | argc, with a generated sidecar | Parsing, validation and completion from a few comments |
| An extension in another language | Its own parser and a usage spec | argc would only wrap it |

The owner adopted this split on 2026-12-14 ([decision](../knowledge/decisions/argc-for-bash-extensions.md)).
