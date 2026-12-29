---
type: decision
status: accepted
date: 2026-12-06
deciders: [skogix]
supersedes: []
superseded_by: []
concerns: []
review: done
reviewed: 2026-12-29
---

# Knowledge layout

Follows the hub's `.skogai/docs/research/lod.md`:

- L1 `AGENTS.md` (`CLAUDE.md` links to it): short, hand-written, non-inferable facts, one hop to L2.
- L2 `.skogai/docs/*.md`, each with `name`/`description`/`level` front matter (`rg '^description:' .skogai/docs` is the index).
- `.claude/rules/*.md`: path-scoped rules that Claude Code loads when matching files are touched. They hold only invariants and link to the L2 doc.
- `FEATURES.md`: the feature inventory and gaps for roadmap planning. `DECISIONS.md`: this file.
- L3 symbol outlines are generated (rust-analyzer, ctags), never written by hand.



2026-12-25: decisions moved to `.skogai/knowledge/decisions/`, see "Decisions are records".

2026-12-27: `DECISIONS.md` is removed, see `decisions-are-records`.
