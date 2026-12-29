---
type: decision
status: accepted
date: 2026-12-11
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Every change is a release

Each change bumps the `Cargo.toml` version (patch for fixes, minor for features) with its `CHANGELOG.md` section, and merges straight to master, so `tag-release.yml` releases it.
