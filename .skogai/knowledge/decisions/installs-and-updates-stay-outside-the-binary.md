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

# Installs and updates stay outside the binary

- No `skogai self-update`. On a hub, mise's `packslip:` backend installs and upgrades `skogai` and verifies its Sigstore signature (`mise up`); a binary that replaced itself would skip that check and leave mise's install records wrong.
- Where there is no mise (Claude Code cloud containers, CI), `scripts/install.sh` installs or updates from a release. It is a shell script because it has to run before `skogai` exists. `--claude` makes it a cloud environment's setup script: it also installs the skill and prints `skogai doctor`, never failing the setup on doctor's verdict.
- A `skogai setup` that changes the machine waits for the write-command conventions in "Hub as one command" (`effect=write`, `--dry-run`, exit 4). It would be `doctor --fix`: each doctor check gets its fix, so `setup` and `doctor` never disagree. Not `init`, which the dot `apply` spec already uses for "apply on an empty dot".

2026-12-29: dropped by skogix on review. Only this record changed; what it led to stays until decided separately.
