---
type: decision
status: accepted
date: 2026-12-10
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Releases are tagged by CI, not by hand

Cloud sessions can't push tags, so `tag-release.yml` tags a new `Cargo.toml` version after `ci` passes on master. Calling `release.yml` as a reusable workflow was rejected because it would change the ref in that identity.

2026-12-11: no deploy key. `tag-release.yml` creates the tag with `GITHUB_TOKEN` and dispatches `release.yml` on it (`workflow_dispatch` at `refs/tags/vX.Y.Z`); the signing identity is still `release.yml@refs/tags/vX.Y.Z`, and packslip pins the workflow and repository, not the trigger event.
