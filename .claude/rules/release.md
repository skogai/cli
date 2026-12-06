---
paths:
  - ".github/**"
  - "Cargo.toml"
  - "Cargo.lock"
  - "mise.toml"
---

# Release and CI

- Never rename `.github/workflows/release.yml` (it is the Sigstore identity hubs verify).
- No dependency that pulls in OpenSSL or C bindgen.
- Pin actions by commit SHA with the version in a comment.
- The tag `vX.Y.Z` must equal the `Cargo.toml` version. Cloud sessions can't push tags: open a bump PR, merge it, and ask the person to push the tag.

Process and constraints: `.skogai/docs/release.md`.
