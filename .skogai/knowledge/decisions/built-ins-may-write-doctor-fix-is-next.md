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

# Built-ins may write; `doctor --fix` is next

- The "few and read-only" rule for built-ins changes to: built-ins are few, and a built-in that writes declares `effect=write` (or `destructive`) in `build_usage_spec()` and follows "Write commands write when run". The first one is `skogai doctor --fix` (see "Installs and updates stay outside the binary"), so `skogai` can set up and manage its own hub.
- Real agent mail (`skogai/agentmail`, hub issues #2–#6) is parked. A way for agents and the owner to talk through the CLI stays on the roadmap, but its shape is open.

2026-12-27: agent mail is no longer parked. It is active but not fully realized, see the hub's `agent-mail-is-off-hold`.

2026-12-29: "Installs and updates stay outside the binary", which this record refers to, was dropped by skogix on review. This record stands.
