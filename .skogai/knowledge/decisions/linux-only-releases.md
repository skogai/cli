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

# Linux-only releases

`release.yml` builds `x86_64` and `aarch64` Linux only. The macOS and Windows builds had no known users and waited in GitHub's macOS runner queue, holding up every release. `scripts/install.sh` refuses other systems with a pointer to `cargo`. Adding a target back is one matrix row (plus `.zip` patterns for Windows).
