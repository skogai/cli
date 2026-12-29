---
type: decision
status: accepted
date: 2026-12-06
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Doctor proves secrets with `fnox check`

`fnox_secrets` runs `mise exec -- fnox check` with all output discarded, because `mise secrets ls` only lists names and proves nothing about decryption.
