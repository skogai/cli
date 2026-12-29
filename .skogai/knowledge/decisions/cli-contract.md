---
type: decision
status: accepted
date: 2026-11-28
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# CLI contract

- Stdout is data only; diagnostics go to stderr. `--json` / `SKOGAI_JSON` switches built-ins to JSON.
- Exit codes: `0` ok or check verdict ("rejection is a value"), `1` runtime, `2` usage, `3` policy/`--strict`, `4` IO/apply. External commands pass their own code through.
- Built-ins are few and read-only (2026-12-11: they may write, see "Built-ins may write"). Anything else is an external `skogai-<name>` executable. Built-ins and `RESERVED_COMMANDS` always win over externals.
- `skogai env` reports an allowlist of keys. It never dumps env vars or fnox secrets.
