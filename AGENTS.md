# AGENTS.md

`CLAUDE.md` is a symlink to this file. Keep this file short and hand-written with non-inferable facts only.

## Repository Boundaries

- This repo (`skogai/cli`) is vendored into the hub at `/home/skogix/skogai/.skogai/src/cli/` as a git submodule.
- Commit, tag, and push inside this directory; update the hub's gitlink commit separately in `/home/skogix/skogai`.
- Pushing a `v*` tag triggers `.github/workflows/release.yml` (cross-platform binaries + Sigstore-signed packslip manifest). Tag must match `Cargo.toml` version (`vX.Y.Z`).

## Dev Environment & Gotchas

- `target` may be a symlink into `~/.cache/mbx/targets/...` (`mr-boxington`). `mbx` writes read-only build artifacts; in sandboxes without `~/.cache/mbx` access, set `CARGO_TARGET_DIR=/tmp/skogai-cli-target` and leave the `target` symlink intact.
- The hub sets `MISE_DEFAULT_CONFIG_FILENAME=.skogai/config/mise.toml` globally. Mise still loads this repo's `mise.toml`, which prepends `./target/debug` to `PATH` so local debug builds shadow the hub's packslip-installed `skogai`.
- Stay pure Rust in `Cargo.toml` (no OpenSSL/C-bindgen deps) so `cross` Linux builds in `release.yml` need no custom images.

## CLI & Exit Code Contract

- Global flags: `--json` (`SKOGAI_JSON`), `-q/--quiet`, `-v/--verbose`, `--color <auto|always|never>`.
- Stdout carries structured data/JSON/JSONL only; diagnostics go to stderr.
- Exit codes: `0` ok / check verdict ("rejection is a value"), `1` runtime error, `2` usage/bad args, `3` policy/strict rejection, `4` IO/apply failure; external `skogai-*` commands pass through their exit code.
- Never leak `fnox` secrets or dump arbitrary env vars in `skogai env` or logs.

## Adding Subcommands

- Add subcommands under `src/cli/`, wire `Command`/`dispatch`/`build_usage_spec()` in `src/cli/mod.rs`, and register names in `BUILTIN_COMMANDS` / `RESERVED_COMMANDS` in `src/ext.rs` (keep `src/main.rs` thin).
- Declare config flags with `#[arg(env = "SKOGAI_...")]` so `usage-lib` exposes them automatically.
- Annotate read/write/destructive semantics in `build_usage_spec()` (`effect`), since `clap` cannot express them directly.
- External `skogai-<name>` commands never enter `build_usage_spec()`: they reach completion through its root `mount run="skogai commands --usage"` (`src/extspec.rs`). Templates live in `examples/commands/` and double as test fixtures.
- Run `mise run check` (`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) before committing.

## Release Continuity (Sigstore)

- **Do not rename `.github/workflows/release.yml`.** Mise's `packslip:` backend pins the Sigstore OIDC workflow identity; renaming breaks upgrades for installed hubs until pins are migrated.
- Man pages and agent skills are shipped as packslip resources (`skogai.1` asset + `skills/skogai` repo skill). Mise only installs static man pages, not `exec:` or `cli-spec`-derived ones.

## Links

- [README.md](README.md) — install, commands, extension model
- [mise.toml](mise.toml) — local dev tasks (`build`, `test`, `lint`, `fmt`, `check`, `usage`, `manpage`, `bump [patch|minor|major|X.Y.Z] [--push]` to cut a release)
- [hk.pkl](hk.pkl) — git hook and lint definitions
- [skills/skogai/SKILL.md](skills/skogai/SKILL.md) — published agent skill
- [.github/workflows/release.yml](.github/workflows/release.yml) — build, usage/manpage export, packslip signing
