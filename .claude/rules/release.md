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
- Every change bumps the version (patch for fixes, minor for features) and moves its `Unreleased` entries under `## [X.Y.Z] - date`; merge straight to master. `scripts/check-version.sh` (pre-commit, `mise run check`, CI) fails when the two disagree.
- The tag `vX.Y.Z` must equal the `Cargo.toml` version. Cloud sessions can't push tags: push the bump to master (fetch first); `tag-release.yml` tags it once CI is green there. Then run `mise run smoke-release vX.Y.Z` (`.skogai/docs/release.md`).

Process and constraints: `.skogai/docs/release.md`.
