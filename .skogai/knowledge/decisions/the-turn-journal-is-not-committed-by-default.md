---
type: decision
status: accepted
date: 2026-12-25
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
---

# The turn journal is not committed by default

skogai-events `journal` only writes the file; committing it is a separate setting, `commit_journal`, off by default. With one switch for both, every turn made a commit, and pushing the public hub published prompts and replies.
