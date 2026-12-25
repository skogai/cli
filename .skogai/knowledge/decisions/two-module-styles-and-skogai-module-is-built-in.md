---
type: decision
status: superseded
date: 2026-12-24
deciders: [skogix]
supersedes: []
superseded_by: [modules-are-argc-scripts]
concerns: []
---

# Two module styles, and `skogai module` is built in

Owner agreed after comparing `argc/` with 0.13.0:

- A module is either a **folder** of executables run by the hub's `module` runner, for plain verbs such as `health`, `test` and `install`, or an **argc script**, once a command needs options, validation or completion. `skogai module new` makes the first, `--argc` the second. This narrows "argc for bash extensions", which knew only the second.
- `module new`, `check` and `kdl` are built in, because nothing released could regenerate an argc module's sidecar. `new` had to come along: a built-in name always wins, so the hub's `skogai-module` can no longer run. The runner and the template stay in the hub.
- An argc module turns argc's exit 1 for a rejected command line into 2 itself, in its last lines, so it keeps the exit code contract under any launcher. `module check` warns when it does not.
- `argc/` is frozen. `skogai config` in Rust is the last thing to take from it (its `modules/skogai-config` is the design); after that everything but `compare/` can go.
