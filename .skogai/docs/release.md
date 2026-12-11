---
name: release
description: How a skogai release is cut, signed and picked up by the hub, and what a cloud session can and can't do. Read before touching release.yml, Cargo.toml version or mise.toml bump.
level: L2
---

# Release and distribution

## Cutting a release

1. `mise run bump [patch|minor|major|X.Y.Z]` is the one command for a release. It needs a clean tree on `master` that is not behind `origin/master`. It edits `Cargo.toml`, runs `cargo update --workspace`, turns `## [Unreleased]` in `CHANGELOG.md` into `## [X.Y.Z] - date` (and adds the compare link), runs `mise run check`, commits `Release vX.Y.Z`, makes an annotated tag and pushes both atomically (`git push --atomic origin HEAD:master vX.Y.Z`). `--no-push` stops after the local tag. GitHub still generates the release notes; `CHANGELOG.md` is the curated record, kept since 0.2.0.
2. The `v*` tag runs `release.yml`: verify the tag equals the `Cargo.toml` version → draft release → build 4 targets (`x86_64`/`aarch64` Linux via `cross`, universal macOS, Windows MSVC) → run the Linux binary to produce `skogai.usage.kdl` and `skogai.1` → `jdx/packslip` signs a manifest with the workflow's OIDC identity (Sigstore, no keys) → publish.
3. The hub picks it up on the next `mise install`/`mise up`, because it pins `latest`. Moving the hub's submodule gitlink is a separate PR in `skogai/skogai`.

The draft step makes sure a release is never visible without its signature. If a run fails midway, a draft is left behind; delete it before re-tagging.

## CLI compatibility

CI runs `scripts/spec-diff.sh`, which compares the built spec with the latest release's `skogai.usage.kdl` using `usage diff`. A breaking change (a removed flag, a narrower value) fails unless the version announces it: a new minor below 1.0, a new major after. `mise run usage:diff [vX.Y.Z]` does the same locally. A usage-lib upgrade can report differences that are only the bridge learning to say more; read the findings before bumping for them.

## Packslip resources

`cli-spec/usage=asset:skogai.usage.kdl`, `man=asset:skogai.1`, `skill/skogai=repo:skills/skogai`. mise installs only static man pages, so the man page must be an asset, not `exec:`. `mise skills sync` links the skill at the matching version.

## Installing without mise

`scripts/install.sh` installs a release where mise isn't available, which includes Claude Code cloud containers (they can't reach the mise installer). It resolves `latest` through the `/releases/latest` redirect, not the API, checks the archive's sha256 against the in-toto subject list inside `packslip.sigstore.json`, and installs the binary and man page; `--claude` adds the skill from the tag's `skills/skogai/SKILL.md`. It relies on asset names staying `skogai-<target>.tar.gz` with the binary at the archive root, so keep them when touching `release.yml`.

## Hard constraints

- **Never rename `release.yml`.** The workflow path is part of the Sigstore identity that installed hubs verify, so renaming it breaks upgrades until every hub's pin is migrated.
- Pure Rust dependencies only (no OpenSSL or bindgen), so `cross` works with stock images.
- Actions are pinned by commit SHA with the version in a comment. Keep it that way when bumping.

## From a cloud session
Pushing to `master` and pushing tags in `skogai/cli` are refused (403), and tag creation through the API is blocked. A cloud thread releases by merging instead, and every PR is a release:

1. Bump the version in the PR itself (patch by default, minor for a new command or flag): `Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md` with `Unreleased` moved under `## [X.Y.Z] - date` and the compare links updated.
2. Merge it. When `ci` passes on master, `tag-release.yml` sees a `Cargo.toml` version with no tag, checks `CHANGELOG.md` has its section, and pushes an annotated `vX.Y.Z` tag on that commit. The tag starts `release.yml` as usual, so the Sigstore identity does not change.
3. Once the release is published, run `mise run smoke-release vX.Y.Z` (`scripts/smoke-release.sh`): it downloads the Linux binary and usage spec through the REST API into a temp dir and checks `--version`, `usage` (identical to the released spec), `env`, `commands`, `doctor` and exit code 2 for an unknown command. It does not verify the signature; `mise install` does that.

`tag-release.yml` pushes the tag with `GITHUB_TOKEN`, which starts no workflows, so it then runs `gh workflow run release.yml --ref vX.Y.Z`. `release.yml` accepts `workflow_dispatch` only on a tag ref that equals the `Cargo.toml` version. No secrets are involved. If a release ever needs a manual tag: `git fetch origin master && git tag -a vX.Y.Z -m "Release vX.Y.Z" origin/master && git push origin vX.Y.Z` (not `mise run bump`, which would bump again).
