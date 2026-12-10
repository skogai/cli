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
- The tag `vX.Y.Z` must equal the `Cargo.toml` version. Cloud sessions can't push tags: open a bump PR, merge it, and ask the person to tag the merged commit and push it (`.skogai/docs/release.md` has the commands).

Process and constraints: `.skogai/docs/release.md`.
