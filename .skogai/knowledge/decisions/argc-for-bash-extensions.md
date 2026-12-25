---
type: decision
status: accepted
date: 2026-12-14
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
---

# argc for bash extensions

Owner chose this after comparing both engines on the same CLI (`.skogai/docs/usage-vs-argc.md`, `argc/`):

- The `skogai` binary stays on clap and `usage-lib`: one definition, effects, output schemas, exit codes, generated docs, a signed release.
- An extension written in bash is an argc script. Its tags are its manifest (commands, settings, tools, `effect`), and it reaches the binary through a generated `skogai-<name>.usage.kdl` sidecar (`skogai module kdl --write`), so it completes and is described like any other extension.
- An extension in another language uses its own parser and ships a usage spec.
- 2026-12-24: folders of executables are a second module style, see "Two module styles".
- `argc/` stays an unshipped prototype. Its module ideas (manifest, `module new/check`, `skogai config` with `SKOGAI_<MODULE>_<KEY>` settings, addressable layers) are candidates for the Rust binary, each decided on its own.
