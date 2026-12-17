---
paths:
  - ".github/**"
  - "Cargo.toml"
  - "Cargo.lock"
  - "mise.toml"
  - "CHANGELOG.md"
---

# Release and CI

- Never rename `.github/workflows/release.yml` (it is the Sigstore identity hubs verify).
- No dependency that pulls in OpenSSL or C bindgen.
- Pin actions by commit SHA with the version in a comment.
- CI runs `scripts/spec-diff.sh`: a breaking CLI change needs a minor bump (a major one after 1.0).
- Every user-visible change adds a line under `## [Unreleased]` in `CHANGELOG.md` (Keep a Changelog sections: Added, Changed, Fixed, Removed).
- Every change bumps the version (patch for fixes, minor for features). Commit the change, then `mise run release <level>`: it bumps, commits `Release vX.Y.Z`, pushes, follows the release and runs `skogai update`. `mise run bump <level>` only edits `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`. With `## [Unreleased]` empty both take the changelog lines from the commit subjects since the last tag, so write commit subjects as changelog lines. `scripts/check-version.sh` (pre-commit, `mise run check`, CI) fails when the two disagree.
- Never tag by hand: push the bump to master (fetch first); `tag-release.yml` tags it once CI is green there. `mise run release:watch` follows ci, the tag and the release, then smoke-tests it (`.skogai/docs/release.md`).

Process and constraints: `.skogai/docs/release.md`.
