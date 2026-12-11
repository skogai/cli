# DECISIONS

Settled choices for the `skogai` CLI. Check here before proposing an alternative, and add new ones at the bottom. Roadmap order and cross-repo decisions (agent identity, mail) are in the hub's [`DECISIONS.md`](https://github.com/skogai/skogai/blob/master/DECISIONS.md).

## 2026-11-27 Language and spec

- Rust, edition 2024, `clap` derive + `usage-lib`. Pure Rust dependencies only, so `cross` builds need no custom images.
- The clap definition is the single source: clap renders `--help`, and `build_usage_spec()` derives the usage spec from it for the man page and completions. What clap can't express (`effect`, env bindings, exit codes, mounts) is added in `build_usage_spec()`, never written by hand somewhere else.

## 2026-11-27 Distribution

- Released only from `v*` tags through `.github/workflows/release.yml`: packslip manifest signed with the workflow's Sigstore OIDC identity, installed by mise's `packslip:` backend. The workflow file is never renamed.
- Man page and agent skill ship as packslip resources (`skogai.1` asset, `skills/skogai` repo dir).

## 2026-11-28 CLI contract

- Stdout is data only; diagnostics go to stderr. `--json` / `SKOGAI_JSON` switches built-ins to JSON.
- Exit codes: `0` ok or check verdict ("rejection is a value"), `1` runtime, `2` usage, `3` policy/`--strict`, `4` IO/apply. External commands pass their own code through.
- Built-ins are few and read-only. Anything else is an external `skogai-<name>` executable. Built-ins and `RESERVED_COMMANDS` always win over externals.
- `skogai env` reports an allowlist of keys. It never dumps env vars or fnox secrets.

## 2026-11-30 Extension completion via mount

External commands never enter the signed spec. `skogai usage` mounts `skogai commands --usage`, which resolves each extension's spec at TAB time (sidecar → `#USAGE` → `--usage` → bare). A spec must declare exactly one `cmd <name>`.

## 2026-12-04 No run journal in git

The skogai-events `journal` option is off for this repo, and `.skogai/logs/` is ignored. The repo is public, and the journal held full prompts and local paths.

## 2026-12-06 Doctor proves secrets with `fnox check`

`fnox_secrets` runs `mise exec -- fnox check` with all output discarded, because `mise secrets ls` only lists names and proves nothing about decryption.

## 2026-12-06 Knowledge layout

Follows the hub's `.skogai/docs/research/lod.md`:

- L1 `AGENTS.md` (`CLAUDE.md` links to it): short, hand-written, non-inferable facts, one hop to L2.
- L2 `.skogai/docs/*.md`, each with `name`/`description`/`level` front matter (`rg '^description:' .skogai/docs` is the index).
- `.claude/rules/*.md`: path-scoped rules that Claude Code loads when matching files are touched. They hold only invariants and link to the L2 doc.
- `FEATURES.md`: the feature inventory and gaps for roadmap planning. `DECISIONS.md`: this file.
- L3 symbol outlines are generated (rust-analyzer, ctags), never written by hand.

## 2026-12-10 Releases are tagged by CI, not by hand

Cloud sessions can't push tags, so `tag-release.yml` tags a new `Cargo.toml` version after `ci` passes on master. It pushes the tag with `GITHUB_TOKEN` and then dispatches `release.yml` on the tag's ref, because a `GITHUB_TOKEN` tag push starts no workflows but a `workflow_dispatch` does. packslip continuity compares the workflow path, not the ref or trigger, so the identity is unchanged. (A deploy key was tried first and dropped on 2026-12-11: no secrets to manage.) Calling `release.yml` as a reusable workflow was rejected because it would change the ref in that identity.

## 2026-12-11 Every change is a release

Each PR bumps the version (patch by default, minor for a new command or flag) and puts its changelog lines under the new `## [X.Y.Z] - date` section, so merging it publishes it through `tag-release.yml`. Threads merge their own PRs once CI is green.
