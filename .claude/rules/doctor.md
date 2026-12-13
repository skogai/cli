---
paths:
  - "src/cli/doctor.rs"
  - "src/cli/doctor/**"
---

# Doctor checks

- `fail` implies `required: true`; `warn` implies `required: false`; an `ok` check can have either. A check that can't run is a `warn` whose detail starts with `skipped:`, never a fail.
- A fail's detail says how to fix it, in one line.
- Commands that may print secrets (`fnox check`) go through `run_silent`; never `run_capture`.
- A group returns an empty Vec when its precondition (hub dir, `.gitmodules`, `fnox.toml`, hub mise config) is absent.
- mise isn't installable in the cloud container: test with the fake `mise` scripts in `tests/cli.rs` and pure `evaluate_*` unit tests.
- Update the long help of `Doctor` in `src/cli/mod.rs` when adding a check, then `mise run docs`.

Catalogue and gating: `.skogai/docs/doctor.md`.
