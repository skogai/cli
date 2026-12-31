# Changelog

All notable changes to `skogai` are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/). Add entries under `## [Unreleased]` as part of each change; `mise run bump` turns that section into the release.

Entries before 0.2.0 were reconstructed from git history.

## [Unreleased]

## [0.19.3] - 2026-12-30

### Added

- A prototype of `skogai mcp` in `.skogai/commands/`, which serves skogai over MCP to agents without a shell. It offers a command only while that command's own check passes. It is in the repo only, not in the release archives.
- The external command `skogai config` in `dist/bin/`, which reads and changes module settings in the system, config and local layers. It is in the repo only, not in the release archives.
- The `skogai-modules` agent skill describes `@meta check`, the tag that holds a module's own check.

### Changed

- `ROADMAP.md` and `FEATURES.md` say what the hub's `skogai project` and `skogai task` already do for work orders and dispatch, and what is still missing.

## [0.19.2] - 2026-12-29

### Added

- The `skogai-workspaces` agent skill: how to open, make and change a workspace with the hub's `skogai workspace`, and when work needs one.

## [0.19.1] - 2026-12-28

### Fixed

- An extension that hangs on `--usage` is stopped together with everything it started. Before, only the extension itself was killed, so a script that opens an editor left that editor running, hidden, after each completion or test run.

## [0.19.0] - 2026-12-28

### Added

- `skogai events hook` rows have a `terminal` field, the hc terminal the session runs in (`HC_TERMINAL_ID`), so a log row can be matched with `hc ls`. It is left out outside hc.

## [0.18.0] - 2026-12-27

### Added

- The global flags reach modules: `skogai --json <name>` runs the module with `SKOGAI_JSON=1`, and `-q`, `-v` and `--color` set `SKOGAI_QUIET`, `SKOGAI_VERBOSE` and `SKOGAI_COLOR`. skogai reads the same variables itself.

### Fixed

- `SKOGAI_JSON=1` was rejected with "invalid value '1' for '--json'"; only `true` and `false` worked. `0`, `no`, `off` and an empty value now mean off.

## [0.17.2] - 2026-12-27

### Removed

- `DECISIONS.md`, which only pointed to `.skogai/knowledge/decisions/`. Links go there directly.

## [0.17.1] - 2026-12-25

### Changed

- The `skogai-modules` skill warns about optional flags that turn into an empty argument.

## [0.17.0] - 2026-12-25

### Added

- The `skogai-modules` skill: how to write, test and convert a module. It ships with the release beside the `skogai` skill.
- `skogai module check` warns about a module that exits 0 when no command is given.

### Changed

- A module is always one argc script. `skogai module new` makes one without `--argc`, which is still accepted and does nothing. The new template has validated choices and exits 2 without a command.

### Removed

- `skogai module new` no longer makes a folder of verbs. Folders already linked to a `module` runner keep running.

## [0.16.2] - 2026-12-25

### Fixed

- `skogai help <name>` and `skogai usage --all` failed when an extension's spec has a `mount` of its own. They now run it and show what it mounts.

## [0.16.1] - 2026-12-25

### Changed

- The decisions in `DECISIONS.md` are one file each in `.skogai/knowledge/decisions/`, read and added with the hub's `skogai decisions`. `DECISIONS.md` only points there.

## [0.16.0] - 2026-12-25

### Added

- skogai-events: the `commit_journal` setting, off by default, commits the turn journal after every turn.

### Changed

- skogai-events: `journal` only writes the journal file. It also committed it after every turn, so the next push published prompts and replies. Set `commit_journal` to get the commits back.

## [0.15.5] - 2026-12-25

### Removed

- The root `install.sh`, `utils/`, `bridges/` and `scripts/init-shell.sh`, added in 0.15.1 for the `argc-completions-generate` skill. The skill uses the ones in the `skogai/argc-completions` checkout. `scripts/install.sh`, which installs `skogai`, stays.

## [0.15.4] - 2026-12-25

### Changed

- The `argc-completions-generate` skill adds completions to the `skogai/argc-completions` checkout at `~/.local/src/argc-completions`, and clones it when it is missing, instead of writing them into this repo.

## [0.15.3] - 2026-12-25

### Added

- `skogai update` pulls the hub (`git pull --ff-only`) after updating skogai, when its branch has an upstream, and looks for submodules and modules only after that. A module pushed from one machine now installs on the others in one run. A hub that has diverged stops the update; nothing is merged or rebased.

## [0.15.2] - 2026-12-25

### Added

- `skogai doctor` warns when an installed skogai Claude Code plugin is out of date (`claude_plugins`), with the `claude plugin update` command to run. A plugin installed before 0.6.0 never updates by itself.

### Fixed

- skogai-events: a journal the repo ignores is written but no longer added to git, so `Stop` rows don't say `journal commit (failed)`.

## [0.15.1] - 2026-12-25

### Added

- `skills/argc-completions-generate`: an agent skill that writes argc completion scripts for any command, copied from sigoden/argc-completions (MIT) with the files it needs: `install.sh`, `utils/`, `bridges/` and `scripts/init-shell.sh`. It works in a checkout of this repo and is not part of the release archives.

### Changed

- `skogai doctor --fix` says to run it again after the next login when it saves `MISE_DEFAULT_CONFIG_FILENAME`, because the hub's tools can only be installed then.

## [0.15.0] - 2026-12-25

### Added

- `skogai doctor --fix` makes the simple repairs and checks again: a private fnox age key, `MISE_DEFAULT_CONFIG_FILENAME` for the next login, missing submodules and missing hub tools. Everything else is listed as `manual` with what to do. `--dry-run` shows the repairs without making them, and a failed one exits 4.

### Changed

- `skogai doctor` says to log in again when the mise variable is already saved, instead of asking for it to be added.

## [0.14.0] - 2026-12-24

### Added

- `skogai module kdl [--write] MODULE...|--all` translates an argc module's comment tags to a usage spec and writes the `skogai-<name>.usage.kdl` sidecar. Choice functions keep completing through `skogai __complete argc`, and an argument that takes no file no longer offers file names.
- `skogai module check [--strict]` finds the mistakes argc accepts silently, and a sidecar that no longer matches its script.
- `skogai module new NAME` makes a folder module from the hub's `module.template/`; `--argc` writes an argc script with its sidecar. It replaces an external `skogai-module`, which is now shadowed.

## [0.13.0] - 2026-12-17

### Changed

- Release Linux only: drop the macOS and Windows builds, which held every release in GitHub's macOS runner queue

## [0.12.0] - 2026-12-17

### Changed

- Add mise run release: bump, commit, push, watch and skogai update in one step; bump takes CHANGELOG.md lines from commit subjects when Unreleased is empty

## [0.11.0] - 2026-12-17

### Changed

- `skogai install` is now `skogai update [VERSION] [--dry-run]`, and it updates everything, not only skogai. In order, stopping at the first step that fails: skogai itself through `mise use --global` past mise's caches (as `install` did); `git submodule update --init` for hub submodules that are not checked out yet, leaving checked-out ones where they are; `mise install` in the hub; then `skogai <name> install` for every external command whose spec has an `install` verb, such as `skogai herdr install`. `--dry-run` prints the steps without running them.

## [0.10.0] - 2026-12-17

### Added

- `skogai install [VERSION]` installs or updates skogai from any directory: it runs `mise use --global --minimum-release-age 0s packslip:github.com/skogai/cli@latest` with `MISE_FETCH_REMOTE_VERSIONS_CACHE=0`, so neither mise's cached version list nor its 24h release-age hold keeps a fresh release away.

## [0.9.1] - 2026-12-17

### Fixed

- `release:watch` ends with an update command that sees the new release: mise caches its version list for an hour, so a plain `mise up` right after a release kept the previous version.

## [0.9.0] - 2026-12-17

### Added

- `skogai doctor` checks `skogai_version`: it warns when the `skogai` that runs is not the one the hub's mise installed and differs from it, such as an old `install.sh` copy first on PATH. A debug build in a checkout is fine.
- `mise run release:watch [commit]` follows a push to master through `ci`, the tag CI makes, `release.yml` and a smoke test of the release, and stops at the first step that fails.
- A pre-push hook (`hk install`) runs `mise run check`, the same checks as CI.

### Changed

- `mise run bump [level]` only edits `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`, for the commit that carries the change. It no longer commits, tags or pushes; CI tags every release. It refuses an empty `Unreleased` section.

## [0.8.1] - 2026-12-17

### Fixed

- A version bump without its `CHANGELOG.md` section now fails at commit time (hk pre-commit), in `mise run check` and in CI, instead of later in `tag-release.yml` after the push. `scripts/check-version.sh` requires the `Cargo.toml` version to equal the newest `## [X.Y.Z]` heading.

## [0.8.0] - 2026-12-17

### Added

- `skogai smallhours` forwards arguments, output, and exit status to the SmallHours CLI installed on PATH.

## [0.7.1] - 2026-12-16

### Fixed

- The build. Merging rebased copies of the 0.6.0 and 0.7.0 commits left a duplicate function in `src/cli/events/rows.rs`, a duplicate `RESERVED_COMMANDS` row, a broken `Cargo.lock` entry and a duplicate `FEATURES.md` row, so CI failed and 0.7.0 was never tagged or released. 0.7.1 is the first release with the 0.7.0 changes below.

## [0.7.0] - 2026-12-14 [UNRELEASED]

### Added

- `skogai events hook|publish|expand` are built in. The skogai-events plugin's hooks run `skogai events hook <Event>` instead of bash and jq, which takes about 3 ms per event instead of 26 (hub #20). The log, the journal and the run log keep their format.
- skogai-events logs `Interrupt` and `PreSkillShellCommand`.

### Changed

- `skogai events expand` accepts the full ID of a session that was published more than once.
- A git step or journal commit that fails is named in the log row instead of failing the hook, and the event is always logged.

### Removed

- The bash `skogai-events` extension and the plugin's `scripts/`. The plugin now needs skogai 0.7.0 or later on PATH.
### Added

- `GLOSSARY.md`: the project's vocabulary (hub, extension, plugin, run, session, verdict and more), with the synonyms to avoid.

## [0.6.0] - 2026-12-14

### Added

- `skogai plugin path <name>` prints the directory of a Claude Code plugin that ships with this binary. Release archives now hold `plugins/` beside the binary, and `scripts/install.sh` installs them into `<prefix>/share/skogai/plugins` (hub #19).
- `skogai env` shows the active agent (`SKOGAI_AGENT`) and the current repo, named after its `origin` remote or else its directory. `skogai doctor` shows both and warns when `SKOGAI_AGENT` is unset (hub #1).
- `skogai doctor` warns when Claude Code is installed but does not know the skogai plugin marketplace.

### Changed

- The marketplace entry for skogai-events runs `skogai plugin path skogai-events`, so the plugin follows the installed skogai. It needs skogai 0.6.0 or later on PATH, and Claude Code asks once to accept the command. Someone who installed it before this has to install it again: `claude plugin install skogai-events@skogai`.

## [0.5.4] - 2026-12-14

### Changed

- DECISIONS.md: bash extensions are argc scripts that reach `skogai` through a generated usage sidecar; the binary stays on clap and usage.

## [0.5.3] - 2026-12-14

### Added

- `argc/`: a prototype of `skogai` written as argc scripts, with its own module and config commands, and tests that compare it with this CLI. It is not part of a release. `.skogai/docs/usage-vs-argc.md` says what each engine does better, based on the same CLI probed in both.

### Fixed

- `--log` offers only `.jsonl` files on `skogai log runs` and `skogai log show` too, not just on `skogai log`.
- `skogai log runs --limit` no longer offers file names.
- `skogai commands --usage` notices sooner that an extension has answered `--usage`.

## [0.5.2] - 2026-12-13

### Changed

- The agent skill says how to write an extension's spec: copy the `skogai-greet.usage.kdl` sidecar, set `effect`, check with `skogai doctor`.
- Docs brought up to date: releases from a cloud session go straight to master, plugins are part of the architecture and feature map, and the spec in `src/cli/spec.rs` is named as the one source.

## [0.5.1] - 2026-12-13

### Fixed

- Merging a version bump releases again: `tag-release.yml` had a duplicate `env` key and failed to parse, so 0.5.0's successor would never have been tagged. Reverts a stale replay of the 0.2.2 workflow change.

## [0.5.0] - 2026-12-13

### Added

- `skogai help [COMMAND]...` explains extensions too. Their page is rendered from their usage spec, so it works even when the command has no `--help`.
- `skogai usage --all` writes every active extension into the spec instead of the `mount`, for consumers that don't run mounts. `usage mcp --spec "$(skogai usage --all)"` serves the whole CLI to an agent.
- `skogai commands --json` reports each command's `effect` (the worst it or a subcommand can do; left out when unknown), and an extension's `description` and `spec` source. The text listing shows the effect as well.
- TAB completes real values: run IDs, outcomes and modules from the run log (it follows `--log`), and command names for `skogai help`.
- The usage spec declares outputs with JSON Schemas (derived from the Rust report types), examples, per-command exit codes, the source link and `min_usage_version`. The man page also has the environment variables skogai reads.
- `skogai doctor` has a `command_specs` check that names an extension whose usage spec is broken. Until now such a spec was ignored without a word.
- `.skogai/docs/reference.md` and the command tables in the README and the skill are generated from the spec (`mise run docs`); a stale one fails the tests.
- CI compares the CLI with the latest release (`mise run usage:diff`), and parses the spec with the oldest usage-lib it has to support (`mise run test:spec-floor`).

### Changed

- `skogai commands --usage` asks extensions for their specs in parallel, so slow ones cost 2s together instead of 2s each at every TAB.
- An extension's sidecar spec is also found beside the file a symlinked executable points to.
- Building needs Rust 1.91, which usage-lib already required.

### Fixed

- `skogai events` had no completion, help or effect: its spec used `\$`, which KDL rejects (skogai-events 0.14.2).
- A `#USAGE` script's examples, completers, outputs, exit codes and long help were dropped when its spec was mounted.
- The spec said `log runs --status` takes several values at once. It takes one and repeats.
- The one-line help of `doctor` names everything it checks.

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

[Unreleased]: https://github.com/skogai/cli/compare/v0.19.3...HEAD
[0.19.3]: https://github.com/skogai/cli/compare/v0.19.2...v0.19.3
[0.19.2]: https://github.com/skogai/cli/compare/v0.19.1...v0.19.2
[0.19.1]: https://github.com/skogai/cli/compare/v0.19.0...v0.19.1
[0.19.0]: https://github.com/skogai/cli/compare/v0.18.0...v0.19.0
[0.18.0]: https://github.com/skogai/cli/compare/v0.17.2...v0.18.0
[0.17.2]: https://github.com/skogai/cli/compare/v0.17.1...v0.17.2
[0.17.1]: https://github.com/skogai/cli/compare/v0.17.0...v0.17.1
[0.17.0]: https://github.com/skogai/cli/compare/v0.16.2...v0.17.0
[0.16.2]: https://github.com/skogai/cli/compare/v0.16.1...v0.16.2
[0.16.1]: https://github.com/skogai/cli/compare/v0.16.0...v0.16.1
[0.16.0]: https://github.com/skogai/cli/compare/v0.15.5...v0.16.0
[0.15.5]: https://github.com/skogai/cli/compare/v0.15.4...v0.15.5
[0.15.4]: https://github.com/skogai/cli/compare/v0.15.3...v0.15.4
[0.15.3]: https://github.com/skogai/cli/compare/v0.15.2...v0.15.3
[0.15.2]: https://github.com/skogai/cli/compare/v0.15.1...v0.15.2
[0.15.1]: https://github.com/skogai/cli/compare/v0.15.0...v0.15.1
[0.15.0]: https://github.com/skogai/cli/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/skogai/cli/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/skogai/cli/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/skogai/cli/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/skogai/cli/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/skogai/cli/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/skogai/cli/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/skogai/cli/compare/v0.8.1...v0.9.0
[0.8.1]: https://github.com/skogai/cli/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/skogai/cli/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/skogai/cli/compare/v0.6.0...v0.7.1
[0.6.0]: https://github.com/skogai/cli/compare/v0.5.4...v0.6.0
[0.5.4]: https://github.com/skogai/cli/compare/v0.5.3...v0.5.4
[0.5.3]: https://github.com/skogai/cli/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/skogai/cli/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/skogai/cli/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/skogai/cli/compare/v0.4.1...v0.5.0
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
