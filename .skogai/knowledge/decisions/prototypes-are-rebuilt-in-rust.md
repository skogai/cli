---
type: decision
status: deprecated
date: 2026-12-11
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Prototypes are rebuilt in Rust

Answer to ROADMAP open question 3: "rebuild everything into rust with mise+usage+etc". The bash/argc prototypes in `skogai2/*` (`skogai-config`, runner modules, core) are design input, not code to adopt. Each one is rebuilt in Rust on the same stack as this binary: clap, `usage-lib`, installed through mise. Whether a rebuilt command is a built-in or a separate `skogai-<name>` binary is decided per command.

2026-12-14: narrowed by "argc for bash extensions". Rebuilding in Rust applies to the `skogai` binary and its built-ins; an extension may stay bash when it is an argc script.

2026-12-29: dropped by skogix on review. Only this record changed; what it led to stays until decided separately.
