---
name: release
description: How a skogai release is cut, signed and picked up by the hub, and what a cloud session can and can't do. Read before touching release.yml, Cargo.toml version or mise.toml bump.
level: L2
---

# Release and distribution

## Cutting a release

1. Every change is a release, from a laptop or a cloud session alike. On a laptop: commit the change, then `mise run release [level]` (`scripts/release.sh`) bumps, commits `Release vX.Y.Z`, pushes, runs `release:watch` and then `skogai update`. The steps underneath: optionally write the change's lines under `## [Unreleased]` in `CHANGELOG.md` (left empty, `bump` fills it with the subjects of the non-merge commits since the last tag), then `mise run bump [patch|minor|major|X.Y.Z]` (`scripts/bump.sh`): it edits `Cargo.toml`, runs `cargo update --workspace`, turns `## [Unreleased]` into `## [X.Y.Z] - date` with its compare link, and runs `scripts/check-version.sh`. It refuses a version whose tag exists, and an empty `Unreleased` with no commits since the last tag. It commits, tags and pushes nothing; commit the bump with the change and push to `master` (`git fetch` first, other threads push there too; on a clash take the next version). The pre-push hook (`hk install` once per clone) runs `mise run check`, the same as `ci.yml`.
   When `ci` passes on master, `tag-release.yml` sees a `Cargo.toml` version with no tag, checks `CHANGELOG.md` has its section, creates an annotated `vX.Y.Z` tag on that commit and dispatches `release.yml` on it. `mise run release:watch [commit]` (`scripts/release-watch.sh`) follows that: the `ci` run, the tag, `release.yml`, then `smoke-release`, and stops at the first step that fails. GitHub generates the release notes; `CHANGELOG.md` is the curated record, kept since 0.2.0.
2. The `v*` tag runs `release.yml`: verify the tag equals the `Cargo.toml` version → draft release → build 2 targets (`x86_64`/`aarch64` Linux via `cross`; macOS and Windows were dropped in 0.13.0) → run the Linux binary to produce `skogai.usage.kdl` and `skogai.1` → `jdx/packslip` signs a manifest with the workflow's OIDC identity (Sigstore, no keys) → publish.
3. The hub picks it up on the next `mise up packslip:github.com/skogai/cli`, because it pins `latest`; within an hour of a release add `MISE_FETCH_REMOTE_VERSIONS_CACHE=0`, because mise caches the version list. mise holds back any version younger than `minimum_release_age` (24h by default since mise 2026.12), so the hub lists skogai in `minimum_release_age_excludes`; without that, a hub that updates on release day stays on an older version. `skogai doctor`'s `skogai_version` warns when the `skogai` that runs is not mise's and differs from it. Moving the hub's submodule gitlink is a separate PR in `skogai/skogai`.

The draft step makes sure a release is never visible without its signature. If a run fails midway, a draft is left behind; delete it before re-tagging.

## CLI compatibility

CI runs `scripts/spec-diff.sh`, which compares the built spec with the latest release's `skogai.usage.kdl` using `usage diff`. A breaking change (a removed flag, a narrower value) fails unless the version announces it: a new minor below 1.0, a new major after. `mise run usage:diff [vX.Y.Z]` does the same locally. A usage-lib upgrade can report differences that are only the bridge learning to say more; read the findings before bumping for them.

## Packslip resources

`cli-spec/usage=asset:skogai.usage.kdl`, `man=asset:skogai.1`, `skill/skogai=repo:skills/skogai`, `skill/skogai-modules=repo:skills/skogai-modules`, `skill/skogai-workspaces=repo:skills/skogai-workspaces`. mise installs only static man pages, so the man page must be an asset, not `exec:`. `mise skills sync` links the skills at the matching version.

## Installing without mise

`scripts/install.sh` installs a release where mise isn't available, which includes Claude Code cloud containers (they can't reach the mise installer). It resolves `latest` through the `/releases/latest` redirect, not the API, checks the archive's sha256 against the in-toto subject list inside `packslip.sigstore.json`, and installs the binary and man page; `--claude` adds the skill from the tag's `skills/skogai/SKILL.md`. It relies on asset names staying `skogai-<target>.tar.gz` with the binary at the archive root, so keep them when touching `release.yml`.

## Hard constraints

- **Never rename `release.yml`.** The workflow path is part of the Sigstore identity that installed hubs verify, so renaming it breaks upgrades until every hub's pin is migrated.
- Pure Rust dependencies only (no OpenSSL or bindgen), so `cross` works with stock images.
- Actions are pinned by commit SHA with the version in a comment. Keep it that way when bumping.

## From a cloud session
A cloud session can push to `master` (since v0.3.0), but not tags, and tag creation through the API is blocked, which is why CI makes every tag. A run dispatched on `refs/tags/vX.Y.Z` signs as `release.yml@refs/tags/vX.Y.Z`, the same identity as a pushed tag.

`mise run smoke-release vX.Y.Z` (`scripts/smoke-release.sh`, also the last step of `release:watch`) downloads the Linux binary and usage spec through the REST API into a temp dir and checks `--version`, `usage` (identical to the released spec), `env`, `commands`, `doctor` and exit code 2 for an unknown command. It does not verify the signature; `mise install` does that.

`tag-release.yml` needs no secret: it creates the tag and the dispatch with its own `GITHUB_TOKEN` (`contents: write`, `actions: write`). A tag made with `GITHUB_TOKEN` starts no workflows, which is why it dispatches `release.yml` itself; `release.yml` refuses to run on anything but a tag. A tag pushed by hand still starts `release.yml` through `push`, and `tag-release.yml` then finds the tag and does nothing.
