---
type: decision
status: accepted
date: 2026-11-27
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Distribution

- Released only from `v*` tags through `.github/workflows/release.yml`: packslip manifest signed with the workflow's Sigstore OIDC identity, installed by mise's `packslip:` backend. The workflow file is never renamed.
- Man page and agent skill ship as packslip resources (`skogai.1` asset, `skills/skogai` repo dir).
