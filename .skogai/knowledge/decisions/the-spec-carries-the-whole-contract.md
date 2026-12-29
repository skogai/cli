---
type: decision
status: accepted
date: 2026-12-13
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# The spec carries the whole contract

- Outputs (with JSON Schemas derived from the Rust report types), exit codes, examples and completers are declared in `src/cli/spec.rs`. The reference, the README and skill tables and the man page are rendered from it. This replaces `BUILTIN_COMMANDS`, a second copy of the descriptions.
- The released spec uses only what usage 6.12.1 parses, the usage-lib in the hub's minimum mise. Newer nodes (`env`, 7.5) go only into documents skogai renders itself.
- Not used, on purpose: `unknown_env` (extensions own `SKOGAI_*` variables too, and it would refuse them), `config` (skogai has no config file yet; this is where `skogai config` should start), `external_subcommand` next to the mount (it would accept any word; the mount knows the real commands), `usage generate sdk` (nothing calls skogai from TypeScript or Python; the outputs are declared, so it works the day something does).
- clap keeps parsing and rendering built-in `--help`. Extensions have no clap definition, so `skogai help <extension>` is rendered by usage-lib.
