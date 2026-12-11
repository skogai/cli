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
- Every user-visible change adds a line under `## [Unreleased]` in `CHANGELOG.md` (Keep a Changelog sections: Added, Changed, Fixed, Removed).
- The tag `vX.Y.Z` must equal the `Cargo.toml` version. Every PR bumps the version (patch; minor for a new command or flag) and moves its changelog lines under `## [X.Y.Z] - date`. Cloud sessions can't push tags: merge the PR once CI is green and `tag-release.yml` tags and releases it. Then run `mise run smoke-release vX.Y.Z` (`.skogai/docs/release.md`).

Process and constraints: `.skogai/docs/release.md`.
