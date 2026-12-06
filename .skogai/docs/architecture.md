---
name: architecture
description: How skogai fits into the hub and how one invocation flows through the code. Read before touching more than one module.
level: L2
---

# Architecture

## Context: where skogai sits

```
skogai/skogai (hub)                       skogai/cli (this repo)
  .skogai/config/mise.toml  ──installs──▶   GitHub release (signed packslip manifest)
    "packslip:github.com/skogai/cli"          skogai-<target> archives
  .skogai/src/cli  (submodule = this repo)    skogai.usage.kdl, skogai.1, skills/skogai
  fnox.toml (age-encrypted secrets)
```

- The hub pins `latest`, so the installed binary only moves when a `v*` tag is released. A merge to `master` changes nothing on installed machines.
- mise builds completions from the signed `skogai.usage.kdl` and installs `skogai.1` as the man page. skogai has no completion code.
- Inside this repo, `mise.toml` puts `./target/debug` first on `PATH`, so a local build shadows the installed one.

## Containers: what runs

| Piece | Lives | Notes |
| --- | --- | --- |
| `skogai` binary | this repo | Read-only built-ins: `usage`, `manpage`, `env`, `doctor`, `commands`, `log` |
| `skogai-<name>` extensions | any commands dir or `PATH` | Run as child processes; describe themselves for completion. See [extensions.md](extensions.md) |
| `skogai-runner` | outside this repo | Writes `run.jsonl`; skogai only reads it. See [run-log.md](run-log.md) |
| mise, fnox, git, usage | installed by the hub | Doctor shells out to them; skogai links no library for them |

## Components: one invocation

`main.rs` → `lib::run_from` parses with clap. A parse error exits `2` (`--help`/`--version` exit `0`). Then `cli::dispatch`:

1. builds `Output` from the global flags ([`src/output.rs`](../../src/output.rs)),
2. resolves `SkogaiContext` once from env + cwd ([context.md](context.md)); this never touches disk beyond `exists()` checks,
3. calls the subcommand's `run(&args, &ctx, &output) -> Result<ExitStatus, SkogaiError>`.

`SkogaiError` variants map 1:1 to exit codes in [`src/error.rs`](../../src/error.rs). `ExternalExit` is the only error not printed, because the child already spoke.

Each subcommand that reports something has a pure `build_report(…)` that takes its inputs (ctx, `PATH`, a `MiseEnv`) as arguments, and a thin `run` that prints the report. Tests call `build_report` with fake inputs. Keep that split for new commands.

`build_usage_spec()` in [`src/cli/mod.rs`](../../src/cli/mod.rs) starts from clap and adds what clap can't express: `effect`, env bindings for flags, exit codes, and the `mount` for externals.
