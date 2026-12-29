---
type: decision
status: accepted
date: 2026-12-17
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# `skogai update` installs everything

Owner: "change skogai install overall to simply call skogai update instead and run and install all things needed". `skogai install` became `skogai update`: skogai through mise (still not a self-update, see "Installs and updates stay outside the binary"), then the hub's missing submodules and `mise install`, then every external command's `install` verb. A module joins the update by offering an `install` verb; the CLI keeps no list of them. Submodules that are already checked out are not reset to the hub's gitlink, so a submodule on a branch ahead of the hub keeps its work.

2026-12-29: "Installs and updates stay outside the binary", which this record refers to, was dropped by skogix on review. This record stands, and `skogai update` is unchanged.
