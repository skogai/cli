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
- Built-ins are few and read-only (2026-12-11: they may write, see "Built-ins may write"). Anything else is an external `skogai-<name>` executable. Built-ins and `RESERVED_COMMANDS` always win over externals.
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

Cloud sessions can't push tags, so `tag-release.yml` tags a new `Cargo.toml` version after `ci` passes on master. Calling `release.yml` as a reusable workflow was rejected because it would change the ref in that identity.

2026-12-11: no deploy key. `tag-release.yml` creates the tag with `GITHUB_TOKEN` and dispatches `release.yml` on it (`workflow_dispatch` at `refs/tags/vX.Y.Z`); the signing identity is still `release.yml@refs/tags/vX.Y.Z`, and packslip pins the workflow and repository, not the trigger event.

## 2026-12-11 Every change is a release

Each change bumps the `Cargo.toml` version (patch for fixes, minor for features) with its `CHANGELOG.md` section, and merges straight to master, so `tag-release.yml` releases it.

## 2026-12-11 Installs and updates stay outside the binary

- No `skogai self-update`. On a hub, mise's `packslip:` backend installs and upgrades `skogai` and verifies its Sigstore signature (`mise up`); a binary that replaced itself would skip that check and leave mise's install records wrong.
- Where there is no mise (Claude Code cloud containers, CI), `scripts/install.sh` installs or updates from a release. It is a shell script because it has to run before `skogai` exists. `--claude` makes it a cloud environment's setup script: it also installs the skill and prints `skogai doctor`, never failing the setup on doctor's verdict.
- A `skogai setup` that changes the machine waits for the write-command conventions in "Hub as one command" (`effect=write`, `--dry-run`, exit 4). It would be `doctor --fix`: each doctor check gets its fix, so `setup` and `doctor` never disagree. Not `init`, which the dot `apply` spec already uses for "apply on an empty dot".

## 2026-12-11 Write commands write when run

Answer to ROADMAP open question 1: "No need for --apply for normal commands." A normal write command writes when it is run. No `--apply` gate, which differs from the mise tasks in agentmail, cloudflare and runner. `--dry-run` previews where a preview helps. `effect=write|destructive` in the spec is what tells an agent a command changes things. `skogai apply` from the dash spec is a command name, not a flag, so it is not affected.

## 2026-12-11 Prototypes are rebuilt in Rust

Answer to ROADMAP open question 3: "rebuild everything into rust with mise+usage+etc". The bash/argc prototypes in `skogai2/*` (`skogai-config`, runner modules, core) are design input, not code to adopt. Each one is rebuilt in Rust on the same stack as this binary: clap, `usage-lib`, installed through mise. Whether a rebuilt command is a built-in or a separate `skogai-<name>` binary is decided per command.

2026-12-14: narrowed by "argc for bash extensions". Rebuilding in Rust applies to the `skogai` binary and its built-ins; an extension may stay bash when it is an argc script.

## 2026-12-11 Built-ins may write; `doctor --fix` is next

- The "few and read-only" rule for built-ins changes to: built-ins are few, and a built-in that writes declares `effect=write` (or `destructive`) in `build_usage_spec()` and follows "Write commands write when run". The first one is `skogai doctor --fix` (see "Installs and updates stay outside the binary"), so `skogai` can set up and manage its own hub.
- Real agent mail (`skogai/agentmail`, hub issues #2–#6) is parked. A way for agents and the owner to talk through the CLI stays on the roadmap, but its shape is open.

## 2026-12-12 Claude Code plugins ship from this repo

Owner: "move out to skogai/cli and since the cli and mise already install skills etc we can add plugins as well". The skogai-events plugin moved here from `skogai/skogai-events` as `plugins/skogai-events/` (`git subtree`, history kept), and the repo is now a Claude Code marketplace (`.claude-plugin/marketplace.json`). Next, so a plugin follows the installed CLI version the way `mise skills sync` makes skills follow it: a `skogai plugin path <name>` built-in and a marketplace entry with a `command` source, which Claude Code re-runs once per session. Packslip has no plugin resource kind and mise links only skills, so the binary has to know where its plugins are. The plugin's bash is a prototype under "Prototypes are rebuilt in Rust".

## 2026-12-13 The spec carries the whole contract

- Outputs (with JSON Schemas derived from the Rust report types), exit codes, examples and completers are declared in `src/cli/spec.rs`. The reference, the README and skill tables and the man page are rendered from it. This replaces `BUILTIN_COMMANDS`, a second copy of the descriptions.
- The released spec uses only what usage 6.12.1 parses, the usage-lib in the hub's minimum mise. Newer nodes (`env`, 7.5) go only into documents skogai renders itself.
- Not used, on purpose: `unknown_env` (extensions own `SKOGAI_*` variables too, and it would refuse them), `config` (skogai has no config file yet; this is where `skogai config` should start), `external_subcommand` next to the mount (it would accept any word; the mount knows the real commands), `usage generate sdk` (nothing calls skogai from TypeScript or Python; the outputs are declared, so it works the day something does).
- clap keeps parsing and rendering built-in `--help`. Extensions have no clap definition, so `skogai help <extension>` is rendered by usage-lib.

## 2026-12-14 argc for bash extensions

Owner chose this after comparing both engines on the same CLI (`.skogai/docs/usage-vs-argc.md`, `argc/`):

- The `skogai` binary stays on clap and `usage-lib`: one definition, effects, output schemas, exit codes, generated docs, a signed release.
- An extension written in bash is an argc script. Its tags are its manifest (commands, settings, tools, `effect`), and it reaches the binary through a generated `skogai-<name>.usage.kdl` sidecar (`skogai module kdl --write`), so it completes and is described like any other extension.
- An extension in another language uses its own parser and ships a usage spec.
- 2026-12-24: folders of executables are a second module style, see "Two module styles".
- `argc/` stays an unshipped prototype. Its module ideas (manifest, `module new/check`, `skogai config` with `SKOGAI_<MODULE>_<KEY>` settings, addressable layers) are candidates for the Rust binary, each decided on its own.

## 2026-12-14 Plugins are found beside the binary

- `skogai plugin path <name>` looks in `plugins/` beside the real executable (release archive, mise), then in `<prefix>/share/skogai/plugins` (`scripts/install.sh`), and in a debug build in the checkout. There is no setting for it: a plugin from another version is what this is there to prevent.
- The marketplace's `command` source uses Claude Code's default `copy` mode, so `mise up` may delete the old version while a session still runs.
- Claude Code shows the command and waits for a person to accept it at install. skogai never accepts it for them, so doctor names the marketplace command but nothing installs plugins by itself.

## 2026-12-14 skogai-events is built in

- `skogai events hook|publish|expand` replace the plugin's bash, under "Prototypes are rebuilt in Rust". A built-in rather than a `skogai-events` binary, because it runs on every tool call and shares the run-log code.
- Every hook command ends in `|| exit 1`. Exit 2 is skogai's usage error and Claude Code's "block this event", so an older `skogai` would otherwise block every tool call.
- `serde_json` has `preserve_order` on, so a logged hook input keeps its key order. `jiff` and `uuid` are the new dependencies; both are pure Rust.

## 2026-12-17 Only CI tags releases

Owner: "ci works". `mise run bump` only edits `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`; it no longer commits, tags or pushes, so a laptop and a cloud session release the same way and nothing tags a commit `ci` hasn't passed. `mise run release:watch` follows the push to the published release, and a pre-push hook runs `mise run check`, after two days in which every master commit failed `ci` and nobody saw it. The hub excludes `packslip:github.com/skogai/cli` from mise's `minimum_release_age`: it is our own signed release, and the 24h default kept the hub a release behind. `doctor --fix` (running `mise up` for the hub) still waits for the write-command conventions.

## 2026-12-17 `skogai update` installs everything

Owner: "change skogai install overall to simply call skogai update instead and run and install all things needed". `skogai install` became `skogai update`: skogai through mise (still not a self-update, see "Installs and updates stay outside the binary"), then the hub's missing submodules and `mise install`, then every external command's `install` verb. A module joins the update by offering an `install` verb; the CLI keeps no list of them. Submodules that are already checked out are not reset to the hub's gitlink, so a submodule on a branch ahead of the hub keeps its work.

## 2026-12-17 The changelog comes from commit subjects by default

Writing a `CHANGELOG.md` line by hand for every release was a step people skipped. When `## [Unreleased]` is empty, `scripts/bump.sh` fills it with the subjects of the non-merge commits since the last tag (skipping `Release vX.Y.Z`). Hand-written entries still win. `mise run release` runs bump, commit, push, `release:watch` and `skogai update` as one command.

## 2026-12-17 Linux-only releases

`release.yml` builds `x86_64` and `aarch64` Linux only. The macOS and Windows builds had no known users and waited in GitHub's macOS runner queue, holding up every release. `scripts/install.sh` refuses other systems with a pointer to `cargo`. Adding a target back is one matrix row (plus `.zip` patterns for Windows).

## 2026-12-24 Two module styles, and `skogai module` is built in

Owner agreed after comparing `argc/` with 0.13.0:

- A module is either a **folder** of executables run by the hub's `module` runner, for plain verbs such as `health`, `test` and `install`, or an **argc script**, once a command needs options, validation or completion. `skogai module new` makes the first, `--argc` the second. This narrows "argc for bash extensions", which knew only the second.
- `module new`, `check` and `kdl` are built in, because nothing released could regenerate an argc module's sidecar. `new` had to come along: a built-in name always wins, so the hub's `skogai-module` can no longer run. The runner and the template stay in the hub.
- An argc module turns argc's exit 1 for a rejected command line into 2 itself, in its last lines, so it keeps the exit code contract under any launcher. `module check` warns when it does not.
- `argc/` is frozen. `skogai config` in Rust is the last thing to take from it (its `modules/skogai-config` is the design); after that everything but `compare/` can go.

## 2026-12-25 The turn journal is not committed by default

skogai-events `journal` only writes the file; committing it is a separate setting, `commit_journal`, off by default. With one switch for both, every turn made a commit, and pushing the public hub published prompts and replies.
