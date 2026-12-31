# AGENTS.md

`CLAUDE.md` is a symlink to this file. Keep this file short and hand-written with non-inferable facts only.

## Repository Boundaries

- This repo (`skogai/cli`) is vendored into the hub at `/home/skogix/skogai/.skogai/src/cli/` as a git submodule.
- Commit, tag, and push inside this directory; update the hub's gitlink commit separately in `/home/skogix/skogai`.
- Pushing a `v*` tag triggers `.github/workflows/release.yml` (cross-platform binaries + Sigstore-signed packslip manifest). Tag must match `Cargo.toml` version (`vX.Y.Z`).
- `.github/workflows/tag-release.yml` pushes that tag itself once `ci` passes on master with a new `Cargo.toml` version and dispatches `release.yml` on it, so a master commit that bumps the version is a release. Every change goes straight to master, bumps the version (patch; minor for a new command or flag) and adds its `CHANGELOG.md` section.

## Dev Environment & Gotchas

- `target` may be a symlink into `~/.cache/mbx/targets/...` (`mr-boxington`). `mbx` writes read-only build artifacts; in sandboxes without `~/.cache/mbx` access, set `CARGO_TARGET_DIR=/tmp/skogai-cli-target` and leave the `target` symlink intact.
- The hub sets `MISE_DEFAULT_CONFIG_FILENAME=.skogai/config/mise.toml` globally. Mise still loads this repo's `mise.toml`, which prepends `./target/debug` to `PATH` so local debug builds shadow the hub's packslip-installed `skogai`.
- Stay pure Rust in `Cargo.toml` (no OpenSSL/C-bindgen deps) so `cross` Linux builds in `release.yml` need no custom images.

## Claude Code Plugins

- `plugins/<name>/` holds Claude Code plugins that ship with the CLI; `.claude-plugin/marketplace.json` at the root makes the repo their marketplace (`/plugin marketplace add skogai/cli`). Each plugin has its own `CLAUDE.md` and tests; CI runs them.
- A plugin change still bumps `Cargo.toml` (every change is a release) and its own `plugin.json` `version`. The marketplace entry runs `skogai plugin path <name>`, so installed copies update when `skogai` does; release archives carry `plugins/` beside the binary.

## Vendored: argc-completions

- `skills/argc-completions-generate/` is an unmodified copy from `sigoden/argc-completions` (MIT, `LICENSES/argc-completions.txt`; at `f140bf8`), except the "Paths and prerequisites" section of its `SKILL.md`. Keep that section when copying it again; don't edit the rest.
- That section sends all work to the `skogai/argc-completions` checkout at `~/.local/src/argc-completions`, which has the scripts, helpers and completions. The copy here can't run on its own.

## CLI & Exit Code Contract

- Global flags: `--json` (`SKOGAI_JSON`), `-q/--quiet`, `-v/--verbose`, `--color <auto|always|never>`.
- Stdout carries structured data/JSON/JSONL only; diagnostics go to stderr.
- Exit codes: `0` ok / check verdict ("rejection is a value"), `1` runtime error, `2` usage/bad args, `3` policy/strict rejection, `4` IO/apply failure; external `skogai-*` commands pass through their exit code.
- Never leak `fnox` secrets or dump arbitrary env vars in `skogai env` or logs.

## Adding Subcommands

- Add subcommands under `src/cli/`, wire `Command`/`dispatch` in `src/cli/mod.rs`, annotate them in `src/cli/spec.rs`, and add the name to `RESERVED_COMMANDS` in `src/ext.rs` (keep `src/main.rs` thin). Then `mise run docs`.
- Declare config flags with `#[arg(env = "SKOGAI_...")]`; `bind_env` in `src/cli/spec.rs` copies them to the spec, because the clap bridge drops them.
- `src/cli/spec.rs` holds what `clap` cannot express: `effect`, outputs and their schemas, exit codes, examples, completers. Tests fail on a command without an effect or output.
- Use only nodes that usage `MIN_USAGE_VERSION` can parse in the released spec: mise answers completion with its built-in usage-lib, and one unknown node breaks all of it. Newer nodes go in `build_docs_spec()`.
- External `skogai-<name>` commands never enter `build_usage_spec()`: they reach completion through its root `mount run="skogai commands --usage"` (`src/extspec.rs`). Templates live in `examples/commands/` and double as test fixtures.
- Run `mise run check` (`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) before committing.

## Release Continuity (Sigstore)

- **Do not rename `.github/workflows/release.yml`.** Mise's `packslip:` backend pins the Sigstore OIDC workflow identity; renaming breaks upgrades for installed hubs until pins are migrated.
- Man pages and agent skills are shipped as packslip resources (`skogai.1` asset, `skills/skogai`, `skills/skogai-modules` and `skills/skogai-workspaces` repo skills). Mise only installs static man pages, not `exec:` or `cli-spec`-derived ones.

## Knowledge Base

Read the doc for the area you touch; each is one hop from here. Claude Code also auto-loads the matching `.claude/rules/*.md` (path-scoped invariants) when you open files in that area.

- [GLOSSARY.md](GLOSSARY.md) — what the project's words mean, and which synonyms to avoid; use these in docs, help text and issues
- [FEATURES.md](FEATURES.md) — what the CLI does, what must keep working, known gaps, 2.0 candidates
- [ROADMAP.md](ROADMAP.md) — commands other SkogAI repos plan or prototype for `skogai`, by milestone, with sources and open questions
- [.skogai/knowledge/decisions/](.skogai/knowledge/decisions/) — settled choices, one file each; run `skogai decisions ls` (or list the directory) before proposing an alternative, add one with `skogai decisions new`
- [.skogai/docs/architecture.md](.skogai/docs/architecture.md) — hub ↔ CLI picture, invocation flow, `build_report`/`run` split
- [.skogai/docs/context.md](.skogai/docs/context.md) — exact `SKOGAI*` path resolution rules
- [.skogai/docs/extensions.md](.skogai/docs/extensions.md) — `skogai-<name>` discovery, exec, spec sources
- [.skogai/docs/doctor.md](.skogai/docs/doctor.md) — check catalogue, gating, rules for new checks
- [.skogai/docs/run-log.md](.skogai/docs/run-log.md) — `run.jsonl` contract read by `skogai log`
- [.skogai/docs/reference.md](.skogai/docs/reference.md) — generated: every built-in with flags, JSON Schemas and exit codes
- [.skogai/docs/usage-vs-argc.md](.skogai/docs/usage-vs-argc.md) — what argc and usage each do better, probed; `argc/` is the prototype behind it, not in releases
- [.skogai/docs/release.md](.skogai/docs/release.md) — cutting a release, packslip, what cloud sessions can't do

Work items live as issues on `skogai/skogai` (milestones: Agent mail → Hub as one command → Orchestration), not in this repo.

## Links

- [README.md](README.md) — install, commands, extension model
- [CHANGELOG.md](CHANGELOG.md) — release history; filled from commit subjects at release unless `Unreleased` already has entries
- [mise.toml](mise.toml) — local dev tasks (`build`, `test`, `lint`, `fmt`, `check`, `usage`, `manpage`, `release [level]` bumps, commits, pushes, waits for the release and runs `skogai update`, `bump [patch|minor|major|X.Y.Z]` only edits the version and changelog (from commit subjects when `Unreleased` is empty), `release:watch` follows a push to the published release, `container:test` builds and smoke-tests in a clean container)
- [hk.pkl](hk.pkl) — git hook and lint definitions
- [skills/skogai/SKILL.md](skills/skogai/SKILL.md) — published agent skill
- [.github/workflows/release.yml](.github/workflows/release.yml) — build, usage/manpage export, packslip signing
