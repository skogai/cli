# Features

- Show the current hook event in the status line (`hook: <stage>`). Details: [.skogai/features/status-line.md](.skogai/features/status-line.md)
- Log each event we act upon, and what we did, as one JSON line to `.skogai/logs/event.jsonl` at the git root. Details: [.skogai/features/event-log.md](.skogai/features/event-log.md)
- Diff as handover: on `Stop`, each turn ends with a journal entry (prompt, reply, actions) in `.skogai/logs/journal.md`, and optional git steps can commit the journal (`commit_journal`), stage (`git add -A`), commit (`wt step commit`) and merge (`wt merge`) on turn start or end, so `git diff --cached` plus the next message is the full context; each `WIP` commit is one round. Details: [DIFF-AS-CONTEXT.md](DIFF-AS-CONTEXT.md)
- Mod settings (`userConfig`): logging and the status line on by default, everything else off: master switch, which events to log, log/journal/state paths, journal, state files, git steps, status line. Details: [README.md#settings](README.md#settings)
- Publish a session to the SkogAI hub (`skogai events publish`): a start and an end row in `skogai log`, with the goal and a reference to the detailed rows in this worktree's log (`skogai events expand`). Details: [README.md#publishing-to-the-skogai-hub](README.md#publishing-to-the-skogai-hub)
