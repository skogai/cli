---
type: decision
status: accepted
date: 2026-12-25
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Decisions are records

The entries of `DECISIONS.md` are now one file each in `.skogai/knowledge/decisions/`, kept with `skogai decisions` (`ls`, `show`, `check`, `new`, `supersede`), here and in the hub. The text moved word for word, so older records have no Context/Decision/Consequences sections. `DECISIONS.md` stays as a pointer because other files link to it.

- `supersede` is for a full replacement. A decision that a later one only narrows or extends stays `accepted` and gets a dated note.
- Where the command isn't installed, the records are plain markdown and the file names are the index.

2026-12-27: `DECISIONS.md` is removed. Links go to this directory.
