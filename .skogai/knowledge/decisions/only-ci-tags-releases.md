---
type: decision
status: deprecated
date: 2026-12-17
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Only CI tags releases

Owner: "ci works". `mise run bump` only edits `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`; it no longer commits, tags or pushes, so a laptop and a cloud session release the same way and nothing tags a commit `ci` hasn't passed. `mise run release:watch` follows the push to the published release, and a pre-push hook runs `mise run check`, after two days in which every master commit failed `ci` and nobody saw it. The hub excludes `packslip:github.com/skogai/cli` from mise's `minimum_release_age`: it is our own signed release, and the 24h default kept the hub a release behind. `doctor --fix` (running `mise up` for the hub) still waits for the write-command conventions.

2026-12-29: dropped by skogix on review. Only this record changed; what it led to stays until decided separately.
