---
paths:
  - "src/**/*.rs"
---

# CLI contract (all of src/)

- Stdout is data only (text table, JSON or JSONL). Every diagnostic goes through `Output::warn` / `verbose_diag` or straight to stderr.
- Return `Result<ExitStatus, SkogaiError>`. Pick the variant by meaning: `Usage` → 2, `Rejected` → 3, `Runtime` → 1, `Io` → 4. Never call `std::process::exit`.
- A check verdict is data: exit 0 unless the user asked for `--strict`.
- Never print fnox output or arbitrary env vars. Use `run_silent` for anything that may print a secret.
- A new subcommand touches `src/cli/mod.rs` (`Command`, `dispatch`), `src/cli/spec.rs` (effect, outputs, examples) and `RESERVED_COMMANDS` in `src/ext.rs`. Then run `mise run docs`; never edit the generated tables in `README.md` and `skills/skogai/SKILL.md` or `.skogai/docs/reference.md` by hand.
- A `--json` report type derives `JsonSchema` next to `Serialize`; its schema ships in the spec, so changing a field is a contract change.
- Keep `fn build_report(inputs…)` pure and `fn run` thin, so tests inject env, `PATH` and `MiseEnv`.

Flow and module map: `.skogai/docs/architecture.md`. Path rules: `.skogai/docs/context.md`.
