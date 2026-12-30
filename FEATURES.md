# FEATURES

What `skogai` does today, what has to keep working, and what is missing. This is the input for the 2.0 roadmap. Work items themselves live as issues on [`skogai/skogai`](https://github.com/skogai/skogai/milestones), in the order set by its [roadmap decision](https://github.com/skogai/skogai/blob/master/.skogai/knowledge/decisions/roadmap-testable-setup-first.md).

State as of 2026-12-13, crate version `0.5.0`.

## What skogai is

One binary that humans and agents use the same way. mise installs it from signed GitHub releases through the `packslip:` backend. Its clap definition plus `src/cli/spec.rs` make the [usage](https://usage.jdx.dev) spec that the binary prints itself, and that spec is the one source for the man page, completions, `reference.md`, the README and skill tables, and what agents read (`usage mcp`). Built-ins are deliberately few. Until `doctor --fix`, they are all read-only (`built-ins-may-write-doctor-fix-is-next`). Everything else is an external `skogai-<name>` executable that skogai finds, describes and runs.

## Feature map

| Area | Feature | Status | Code |
| --- | --- | --- | --- |
| Contract | Global `--json` (`SKOGAI_JSON`), `-q`, `-v`, `--color` | `--json` works on built-ins. `--color` and `-v` are parsed but change nothing yet | `src/output.rs` |
| Contract | Stdout carries data only, diagnostics go to stderr | Holds for every built-in | all commands |
| Contract | Exit codes 0/1/2/3/4, external codes passed through unchanged | Done; codes are listed in the usage spec | `src/error.rs` |
| Spec | `skogai usage [--all]`: KDL spec with `effect`, env bindings, outputs with JSON Schemas, exit codes, examples, completers, and a `mount` for externals (`--all` writes them out, for `usage mcp`) | Done | `src/cli/spec.rs` |
| Spec | `skogai help [COMMAND]...` for built-ins and extensions | Done | `src/cli/help.rs` |
| Spec | Reference, README table and skill table generated from the spec | Done; a stale file fails `cargo test` | `tests/docs.rs` |
| Spec | Compatibility: `usage diff` against the latest release, and the spec parses with the oldest supported usage | Done, in CI | `scripts/spec-diff.sh`, `tests/spec-floor/` |
| Spec | `skogai manpage` (hidden): troff page rendered from the same spec | Done; shipped as the `skogai.1` release asset | `src/cli/manpage.rs` |
| Spec | Completions | Built by mise from the signed spec (`mise completion zsh --tool skogai`), so skogai itself writes no completion script. Values (run IDs, outcomes, modules, commands) come from `skogai __complete` | release resources, `src/cli/complete.rs` |
| Context | `skogai env`: the active agent and repo, and resolved `SKOGAI*` paths with source (`env`/`default`) and whether each exists | Done | `src/context.rs`, `src/cli/env.rs` |
| Extensions | Discovery of `skogai-<name>` in `$SKOGAI_COMMANDS`, local/config/system `commands/`, then `PATH`. Nearest wins and built-ins always win | Done | `src/ext.rs` |
| Extensions | `skogai <name> …` runs the extension with stdio inherited, injects unset `SKOGAI*` dirs, passes its exit code through | Done. Global flags are not passed on (see gaps) | `src/ext.rs` |
| Extensions | `skogai commands [--json]`: built-ins plus externals, with description, effect and shadowing | Done | `src/cli/commands.rs` |
| Extensions | `skogai commands --usage`: each extension's spec from a sidecar `.usage.kdl`, a `#USAGE` header, `--usage` (2s timeout), or a bare pass-through | Done; `examples/commands/` has one template per source | `src/extspec.rs` |
| Extensions | `skogai module new\|check\|kdl`: make an argc module, check modules, generate their usage sidecar | Done; `check` and `kdl` need `argc` on `PATH` | `src/cli/module.rs`, `src/argc.rs` |
| Extensions | Live demo extension `skogai demo` inside this repo | Done | `.skogai/commands/` |
| Doctor | `skogai doctor [--strict] [--fix [--dry-run]] [--json]`: one verdict over path, tool, mise, git, fnox, shell and commands checks; `--strict` exits 3 on a fail; `--fix` makes the simple repairs | Done, covers every step of the hub's fresh-machine setup (Hub bootstrap milestone, closed) | `src/cli/doctor.rs`, `src/cli/doctor/` |
| Log | `skogai log runs` / `log show <id>`: read-only reader for the append-only `run.jsonl` written by `skogai-runner` and by `skogai events publish` | Done | `src/cli/log.rs` |
| Events | `skogai events hook`: logs Claude Code hook events per worktree, with optional journal, state files and git steps. `events publish` / `expand`: one run per session in `run.jsonl`, and back to its rows | Done | `src/cli/events/` |
| Release | Tag `vX.Y.Z` builds 2 targets (Linux x86_64 and aarch64), uploads usage spec and man page, signs a packslip manifest through Sigstore, then publishes | Done | `.github/workflows/release.yml` |
| Release | `mise run bump [patch\|minor\|major\|X.Y.Z]` edits the version and `CHANGELOG.md` in the working tree; `tag-release.yml` tags it once `ci` passes on master; `mise run release:watch` follows ci, tag, release and smoke test; a pre-push hook runs `mise run check` | Done | `scripts/bump.sh`, `scripts/release-watch.sh`, `hk.pkl` |
| Release | `scripts/install.sh [--claude]`: install or update from a release without mise, sha256 checked against the packslip manifest; `--claude` adds the skill for Claude Code cloud containers | Done; no Sigstore signature check (mise does that) | `scripts/install.sh` |
| Agents | Repo skill `skills/argc-completions-generate`: writes argc completion scripts for any command into the `skogai/argc-completions` checkout at `~/.local/src/argc-completions` | Needs that checkout; not in releases | `skills/argc-completions-generate/SKILL.md` |
| Release | Agent skill `skills/skogai` shipped as a packslip resource | Done; its command table is generated | `skills/skogai/SKILL.md` |
| Plugins | Claude Code marketplace in this repo (`.claude-plugin/marketplace.json`); `plugins/skogai-events` logs sessions and publishes one run per session to `run.jsonl` | Done. `skogai plugin path <name>` finds a plugin beside the binary, so plugins follow the installed version | `plugins/`, `src/cli/plugin.rs` |
| Infra | `fs::atomic_write` (temp file + rename, keeps the file mode, skips identical content) | Built and tested, used by nothing yet. It is groundwork for write commands | `src/fs.rs` |

## What has to keep working

These are load-bearing. A 2.0 can add to them but should not break them without a [decision](.skogai/knowledge/decisions/).

1. **One definition is the source of truth.** The clap definition in `src/cli/` drives `--help` directly and seeds `build_usage_spec()` in `src/cli/spec.rs`, which drives the man page, completions, the generated docs and agent discovery. Nothing is written by hand. Metadata added only in `src/cli/spec.rs` (`effect`, exit codes, examples) does not show up in `--help`.
2. **Signed release identity.** `release.yml` keeps its name, and builds stay pure Rust, so `cross` needs no custom images and installed hubs keep upgrading.
3. **The stream and exit contract.** Agents parse stdout and branch on exit codes. "Rejection is a value": a check verdict exits 0 unless `--strict`.
4. **Externals stay out of the signed spec.** They reach completion only through the `mount`, so adding an extension never needs a release.
5. **No secrets leave.** `env` lists an allowlist only. Doctor runs `fnox check` with all output discarded.

## Known issues and gaps

Each of these was checked against `master` on 2026-12-06 and updated on 2026-12-13.

1. **Fixed in 0.3.2: the hub was found wrongly inside the vendored submodule.** Hub detection took the nearest ancestor with any `.skogai/` directory. This repo has its own `.skogai/commands/`, so inside `$hub/.skogai/src/cli`, `SKOGAI` resolved to the submodule and doctor skipped the hub's mise checks (seen with v0.3.1 on the hub). Detection now looks for the hub marker `.skogai/config/mise.toml` first.
2. **Fixed in 0.18.0: global flags didn't reach externals.** They are passed on as `SKOGAI_JSON=1`, `SKOGAI_QUIET=1`, `SKOGAI_VERBOSE` and `SKOGAI_COLOR`.
3. **Errors are text only.** With `--json`, an error is still `error: …` on stderr with no JSON form. That is fine for humans, but an agent has only the exit code.
4. **`--color` and `-v` are no-ops.** No built-in prints color, and nothing calls `verbose_diag`.
5. **`log` ignores `--json`.** It always prints JSONL, and its read errors exit `2` where the contract says IO is `4`. The run-log contract may intend this; it needs a decision.
6. **Fixed in 0.5.0: doctor's one-line help was stale.** There is one copy now.
7. **Fixed in 0.5.0: completion was slow with many bare extensions.** They are asked in parallel, so the worst case is one 2s timeout per TAB. There is no cache.
8. **Release housekeeping.** A leftover empty draft release named `v0.1.2` sits next to the real one. Deleting it needs the owner (a cloud session is not allowed to).
9. **Fixed in 0.5.0: the skill and README were hand-kept copies** of the command list. Both tables are generated.

## 2.0 candidates

This is a proposal for discussion, grouped by the hub milestones, in roadmap order. It predates the end-vision conversation of 2026-12-13 and will be rewritten from it. The commands other repos plan for `skogai` are collected in [ROADMAP.md](ROADMAP.md).

**Before 2.0, small fixes:** deleting the `v0.1.2` draft.

**Done in 0.15.0: `doctor --fix`** (`built-ins-may-write-doctor-fix-is-next`), see `.skogai/docs/doctor.md`.

**Agent mail (parked 2026-12-11, 5 open issues):**
- `skogai-mail` as an external first (`inbox`, `read`, `send`, `reply`), promoted to a built-in later (hub #3). It needs `AGENTMAIL_TOKEN` granted per command through `mise x --secrets` (hub #2).

**Hub as one command (no issues yet):** agent tasks, submodule sync and gitlink bumps behind `skogai`. These are the first **write** commands, so they need:
- the `effect=write|destructive` annotations used for real, and the write convention in `write-commands-write-when-run` (write when run, `--dry-run` to preview),
- `fs::atomic_write` and exit `4` on apply failure,
- more doctor checks that become `--fix` actions (completions).

**Orchestration (first version in the hub since 2026-12-30):** herdr and work orders on top of identity and mail. The hub's external commands `skogai project` and `skogai task` list the projects, keep tasks as GitHub issues, start a worker on an approved one in its own worktree and `hc` terminal, and take its report. Still missing: work that spans repos, starting tasks by themselves, agents in the cloud and a view in the dashboard. A Rust `run.jsonl` writer would belong here, so `log` reads skogai's own runs (today only `skogai events publish` writes it, one run per Claude session).

**Contract hardening (what would make it "2.0"):**
- Structured JSON errors on stderr when `--json` is set (issue 3).
- Either implement `--color`/`-v` or drop them (issue 4).
- Version the JSON shapes of `env`, `doctor` and `commands`. Their schemas are in the spec since 0.5.0, but `usage diff` doesn't compare schemas yet.
