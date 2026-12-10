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

## Packslip resources

`cli-spec/usage=asset:skogai.usage.kdl`, `man=asset:skogai.1`, `skill/skogai=repo:skills/skogai`. mise installs only static man pages, so the man page must be an asset, not `exec:`. `mise skills sync` links the skill at the matching version.

## Hard constraints

- **Never rename `release.yml`.** The workflow path is part of the Sigstore identity that installed hubs verify, so renaming it breaks upgrades until every hub's pin is migrated.
- Pure Rust dependencies only (no OpenSSL or bindgen), so `cross` works with stock images.
- Actions are pinned by commit SHA with the version in a comment. Keep it that way when bumping.

## From a cloud session

Pushing to `master` and pushing tags in `skogai/cli` are refused (403), and tag creation through the API is blocked. A release from a cloud thread is therefore: a PR with the version bump (`Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md` with `Unreleased` moved under the new version and date), merge it, then the person tags the merged commit on their machine: `git fetch origin master && git tag -a vX.Y.Z -m "Release vX.Y.Z" origin/master && git push origin vX.Y.Z`. Don't suggest `mise run bump` for that step, because it would bump the version again.
