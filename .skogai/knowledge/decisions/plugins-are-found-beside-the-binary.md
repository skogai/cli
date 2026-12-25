---
type: decision
status: accepted
date: 2026-12-14
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
---

# Plugins are found beside the binary

- `skogai plugin path <name>` looks in `plugins/` beside the real executable (release archive, mise), then in `<prefix>/share/skogai/plugins` (`scripts/install.sh`), and in a debug build in the checkout. There is no setting for it: a plugin from another version is what this is there to prevent.
- The marketplace's `command` source uses Claude Code's default `copy` mode, so `mise up` may delete the old version while a session still runs.
- Claude Code shows the command and waits for a person to accept it at install. skogai never accepts it for them, so doctor names the marketplace command but nothing installs plugins by itself.
