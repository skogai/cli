---
type: decision
status: deprecated
date: 2026-12-25
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# The turn journal is not committed by default

skogai-events `journal` only writes the file; committing it is a separate setting, `commit_journal`, off by default. With one switch for both, every turn made a commit, and pushing the public hub published prompts and replies.

2026-12-29: dropped by skogix on review. Only this record changed; what it led to stays until decided separately.
