---
name: skogai-workspaces
description: Open, close, make or change a workspace, a Herdr space with its tabs, splits and agents set up from one file like a tmux session script. Use when asked to open or spawn a workspace, set up a workspace for a project or repo, add a tab or an agent to one, or decide whether work needs a workspace, a standing agent or a temporary worker.
---

# skogai workspaces

A workspace is one JSON file that `skogai workspace` turns into a space in the Herdr window. Session is space, window is tab, pane is split. The files and their format are in the hub, `$SKOGAI/config/commands/workspace/` (`README.md` there).

```sh
skogai workspace ls                          # which exist, which are open
skogai workspace up <name>                   # open it; safe to run again, --show switches to it
skogai workspace down <name>                 # close the tabs its file names
skogai workspace new <name> --cwd <folder>   # write a file with a shell and a git tab
```

The Herdr window must be open. If `skogai workspace` is missing, the hub is older than this skill: `skogai update`.

## Pick the smallest thing that does the job

1. **One task with an end:** a temporary worker, `hc run --bg --name <repo>-<task> --cwd <folder> claude "<task>"`. No workspace. See the `herdr-core` skill.
2. **A place Skogix returns to,** with the same folders and commands each time: a workspace file.
3. **A duty that outlives every project and must answer Steer replies:** a workspace with a standing agent. It costs memory all day, so ask Skogix first.

A repo alone earns neither 2 nor 3.

## Make one

1. Check `skogai workspace ls` for one that already fits; a tab there is better than a new workspace.
2. `skogai workspace new <name> --cwd <folder> --about "<one line>"`, then edit the file it prints. Give each tab a `name`, and a `run` that shows something useful on opening: a health check, a dev server, `lazygit`.
3. Only put commands in `run` that are safe to run at every opening. Nothing that deploys, deletes or changes a live service, and no secrets: the hub is public.
4. `skogai workspace up <name>`, then `hc read <terminal>` on the terminals it prints, to see that each command started.
5. Commit the file in the hub.

`up` does not change a tab that is already there. After editing one, `down` and `up` again; look first at what runs in it.

## Add a standing agent

1. Name it `<name>-orchestrator` and add it to `$SKOGAI/config/commands/herdr/panes.json` with `"space": "<name>"`, a `cwd`, an `argv` and a `task` file with its instructions. `infra-orchestrator` is the example. Never make it a tab in the workspace file.
2. `skogai workspace up <name>` starts it. On the machine with the herdr timer, the timer then keeps it alive.
3. For Steer replies: `steer init --workspace <name>:<Label>:<name>-orchestrator`, restart `steer.service`, and check with `steer doctor --all`. The `steer-workspaces` skill has the rest, retiring one included.

## Hand work to a workspace

`hc send <name>-orchestrator "<task>"`, with the goal, what Skogix approved and its limits. `infra` owns containers and Cloudflare. `skogai herdr panes` shows who is up.

## Closing

`down` leaves standing agents, tabs made by hand, and tabs where an agent is working. Use `--force` only when Skogix says that work can stop. A standing agent that is only killed comes back within five minutes; take it out of `panes.json` to retire it.
