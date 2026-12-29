---
type: decision
status: accepted
date: 2026-11-30
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Extension completion via mount

External commands never enter the signed spec. `skogai usage` mounts `skogai commands --usage`, which resolves each extension's spec at TAB time (sidecar → `#USAGE` → `--usage` → bare). A spec must declare exactly one `cmd <name>`.
