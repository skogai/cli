---
paths:
  - "tests/**"
---

# Integration tests

- Start every process with `isolated_cmd(cwd, home)`, which clears the `SKOGAI*` and `XDG_*_HOME` vars, `MISE_SHELL`, `__MISE_*`, `CLAUDECODE` and `SHELL`. Add any new env var the CLI reads to that list.
- Build fixtures in a `tempdir()`; never read the real `$HOME`, hub or `PATH`.
- Fake external tools (mise, git) as `#!/bin/sh` scripts in a temp `bin/` dir put on `PATH`.
- Assert exit codes and keep stdout and stderr separate in every assertion.
- If `target` is an unwritable symlink, run with `CARGO_TARGET_DIR=/tmp/skogai-cli-target`.
