---
type: decision
status: accepted
date: 2026-12-14
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# skogai-events is built in

- `skogai events hook|publish|expand` replace the plugin's bash, under "Prototypes are rebuilt in Rust". A built-in rather than a `skogai-events` binary, because it runs on every tool call and shares the run-log code.
- Every hook command ends in `|| exit 1`. Exit 2 is skogai's usage error and Claude Code's "block this event", so an older `skogai` would otherwise block every tool call.
- `serde_json` has `preserve_order` on, so a logged hook input keeps its key order. `jiff` and `uuid` are the new dependencies; both are pure Rust.

2026-12-29: "Prototypes are rebuilt in Rust", which this record refers to, was dropped by skogix on review. This record stands.
