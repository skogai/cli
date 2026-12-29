---
type: decision
status: accepted
date: 2026-11-27
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Language and spec

- Rust, edition 2024, `clap` derive + `usage-lib`. Pure Rust dependencies only, so `cross` builds need no custom images.
- The clap definition is the single source: clap renders `--help`, and `build_usage_spec()` derives the usage spec from it for the man page and completions. What clap can't express (`effect`, env bindings, exit codes, mounts) is added in `build_usage_spec()`, never written by hand somewhere else.
