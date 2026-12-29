---
type: decision
status: accepted
date: 2026-12-17
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# The changelog comes from commit subjects by default

Writing a `CHANGELOG.md` line by hand for every release was a step people skipped. When `## [Unreleased]` is empty, `scripts/bump.sh` fills it with the subjects of the non-merge commits since the last tag (skipping `Release vX.Y.Z`). Hand-written entries still win. `mise run release` runs bump, commit, push, `release:watch` and `skogai update` as one command.
