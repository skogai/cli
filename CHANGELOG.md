# Changelog

All notable changes to `skogai` are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/). Add entries under `## [Unreleased]` as part of each change; `mise run bump` turns that section into the release.

Entries before 0.2.0 were reconstructed from git history.

## [Unreleased]

## [0.4.1] - 2026-12-12

### Fixed

- `skogai events publish` (skogai-events 0.14.1) works on macOS: `flock` is optional, the row ids come from `uuidgen` where there is no `/proc`, and the latest session is found without `tac`. Before, the SessionEnd publish failed silently there.
- `skogai events expand` exits `2` on an unknown or ambiguous run and on a missing hub, like `skogai log show`.
- FEATURES.md and `.skogai/docs/run-log.md` name `skogai events publish` as a second `run.jsonl` writer.

## [0.4.0] - 2026-12-12

### Added

- `plugins/skogai-events/`: the skogai-events Claude Code plugin (moved from `skogai/skogai-events` with its history). It logs every hook event to the worktree's `.skogai/logs/event.jsonl` and publishes each session to the hub that `skogai log` reads. `skogai events publish|expand` is its external command, `plugins/skogai-events/cli/skogai-events`.
- `.claude-plugin/marketplace.json`: the repo is a Claude Code marketplace (`/plugin marketplace add skogai/cli`, then `/plugin install skogai-events@skogai`).
- CI runs the plugin's tests.

## [0.3.2] - 2026-12-11

### Fixed

- Hub detection looks for the nearest ancestor with `.skogai/config/mise.toml` before falling back to the nearest `.skogai/` dir. Inside the vendored `$hub/.skogai/src/cli`, `SKOGAI` used to resolve to the submodule, and `doctor` skipped the hub's mise checks.

## [0.3.1] - 2026-12-11

### Fixed

- `scripts/install.sh` writes the new binary to a per-run temp file before renaming it, so overlapping installs can't expose a half-written binary, and its PATH note says how to add the directory.

### Added

- `scripts/test-install.sh` (`mise run test:install`, run in CI): offline test of the installer against a fake release, covering a fresh install, a same-version rerun, `--claude`, a checksum mismatch that keeps the old binary, and an update.

## [0.3.0] - 2026-12-11

### Added

- `tag-release.yml`: once CI passes on master, a `Cargo.toml` version without a tag is tagged automatically and `release.yml` is dispatched on the tag. No secret is needed; `release.yml` accepts `workflow_dispatch` and refuses to run on anything but a tag.
- `mise run smoke-release [vX.Y.Z]` (`scripts/smoke-release.sh`): downloads a published release's Linux binary and checks it in a throwaway directory.
- `scripts/install.sh`: installs or updates `skogai` from a GitHub release on machines without mise, checking the archive's sha256 against the release's packslip manifest. `--claude` also installs the version-matched agent skill and prints `skogai doctor`, for a Claude Code cloud environment's setup script.

## [0.2.1] - 2026-12-10

### Added

- Container test setup: `mise run container:test` builds `.skogai/container/Containerfile` (fmt, clippy and tests run in the build) and smoke-tests the binary as a fresh user; `mise run container:shell` opens a shell in the image.

### Changed

- `mise run bump` now pushes the release commit and tag by default (`--no-push` keeps it local) and refuses to run off `master` or behind `origin/master`.

## [0.2.0] - 2026-12-10

The `skogai` binary, usage spec, man page and skill are unchanged from 0.1.3. This release adds the changelog and the repository's knowledge base. It was never tagged; 0.2.1 is the first release that carries it.

### Added

- `CHANGELOG.md`, kept from this release on; `mise run bump` now dates the `Unreleased` section.
- Knowledge base for agents and contributors: `.claude/rules/` (CLI contract, doctor, extensions, release, run log, tests), `.skogai/docs/`, `DECISIONS.md` and `FEATURES.md` as the input for the 2.0 roadmap.
- Live demo extension `skogai demo` in `.skogai/commands/`, used when working inside this repository.

## [0.1.3] - 2026-12-04

### Added

- `skogai doctor` checks for the hub's mise setup: `MISE_DEFAULT_CONFIG_FILENAME` is set, `mise config ls` lists `.skogai/config/mise.toml`, mise meets the hub's `min_version`, and every hub tool is installed.
- `skogai doctor` checks that hub submodules are checked out, that the fnox age key exists with mode 600, and that the hub's secrets decrypt (`fnox check` through `mise exec`, values never printed).
- `skogai doctor` checks that mise is active in the shell (or through the Claude Code `SessionStart` hook) and that `skogai` completions are available.

### Fixed

- The fnox age key is also looked up under `%USERPROFILE%` when `HOME` is unset.

## [0.1.2] - 2026-12-04

### Added

- `skogai usage` mounts external command specs (`skogai commands --usage`), so `skogai-<name>` extensions get completions.
- `mise run bump [patch|minor|major|X.Y.Z] [--push]` release task.

## [0.1.1] - 2026-11-29

### Added

- `skogai env`, `skogai doctor`, `skogai log runs` and `skogai log show`, plus CI.

## [0.1.0] - 2026-11-27

### Added

- First release: the `skogai` CLI scaffold with its usage spec, and the signed packslip release workflow.

[Unreleased]: https://github.com/skogai/cli/compare/v0.4.1...HEAD
[0.4.1]: https://github.com/skogai/cli/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/skogai/cli/compare/v0.3.2...v0.4.0
[0.3.2]: https://github.com/skogai/cli/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/skogai/cli/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/skogai/cli/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/skogai/cli/compare/v0.1.3...v0.2.1
[0.2.0]: https://github.com/skogai/cli/compare/v0.1.3...4637a74
[0.1.3]: https://github.com/skogai/cli/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/skogai/cli/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/skogai/cli/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/skogai/cli/releases/tag/v0.1.0
