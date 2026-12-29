---
type: decision
status: accepted
date: 2026-12-12
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Claude Code plugins ship from this repo

Owner: "move out to skogai/cli and since the cli and mise already install skills etc we can add plugins as well". The skogai-events plugin moved here from `skogai/skogai-events` as `plugins/skogai-events/` (`git subtree`, history kept), and the repo is now a Claude Code marketplace (`.claude-plugin/marketplace.json`). Next, so a plugin follows the installed CLI version the way `mise skills sync` makes skills follow it: a `skogai plugin path <name>` built-in and a marketplace entry with a `command` source, which Claude Code re-runs once per session. Packslip has no plugin resource kind and mise links only skills, so the binary has to know where its plugins are. The plugin's bash is a prototype under "Prototypes are rebuilt in Rust".

2026-12-29: "Prototypes are rebuilt in Rust", which this record refers to, was dropped by skogix on review. This record stands.
