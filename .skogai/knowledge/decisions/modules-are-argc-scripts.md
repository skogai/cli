---
type: decision
status: superseded
date: 2026-12-25
deciders: [skogix]
supersedes: [two-module-styles-and-skogai-module-is-built-in]
superseded_by: [module-framework]
concerns: []
review: done
reviewed: 2026-12-29
---

# Modules are argc scripts

Owner, after `skogai decisions` was ported from hand-written parsing to argc: this is how modules work overall.

- A module is one argc script. The folder of executables with its `module` runner and template is gone from the hub, and `skogai module new` makes only argc scripts. A plain verb is one tagged function, so the second style saved little, and it had no validation or completion.
- Values that can be listed are validated by argc through a choice function (`` [`fn`] ``). `` [?`fn`] ``, which only suggests, is for values that may be new.
- A command that wraps another program's CLI (`skogai-hub`, `skogai-fj`), or is not bash, is an extension with its own usage spec, not a module.
- `new`, `check` and `kdl` stay built in. An argc module turns argc's exit codes into skogai's in its last lines: 2 for a rejected command line and for no command. `module check` warns when it does not.
- How to write one is the `skogai-modules` skill, shipped with the release so it matches the installed `module new`.
- `argc/` stays frozen; `skogai config` in Rust is the last thing to take from it.

2026-12-29: skogix on review: "argc stands - but they can be done folder style if need be". The tooling is unchanged.
