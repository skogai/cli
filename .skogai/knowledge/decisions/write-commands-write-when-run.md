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

# Write commands write when run

Answer to ROADMAP open question 1: "No need for --apply for normal commands." A normal write command writes when it is run. No `--apply` gate, which differs from the mise tasks in agentmail, cloudflare and runner. `--dry-run` previews where a preview helps. `effect=write|destructive` in the spec is what tells an agent a command changes things. `skogai apply` from the dash spec is a command name, not a flag, so it is not affected.
