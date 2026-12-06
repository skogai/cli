---
paths:
  - "src/cli/log.rs"
---

# Run log reader

- Read-only: never create the log file or its directory.
- The `log runs` key order (`run, module, revision, started, ended, outcome, verdict, changed`) and exit codes are an external contract with `skogai-runner`'s `tests/log.bats`. Don't change them unilaterally.

Contract: `.skogai/docs/run-log.md`.
