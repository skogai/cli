# skogai CLI

The `skogai` command: the one entry point that people and agents use to run, describe and check things in a SkogAI setup. Words that span repos, such as work order and thread, belong to the hub's own glossary.

## Language

### Places

**Hub**:
The `skogai/skogai` repo as checked out on a machine: the root that holds the shared setup and the component repos.
_Avoid_: using it for the **run log** (the skogai-events plugin does) or for a chat or agent server

**Repo**:
The git repository a command is run in, named after its remote. It may be the **hub** or anything else.
_Avoid_: project, workspace

### Commands

**Command**:
Anything run as `skogai <name>`. It is either a **built-in** or an **extension**.

**Built-in**:
A command that is part of the `skogai` binary and is released with it.
_Avoid_: core command, internal command

**Extension**:
A command that lives outside the binary as its own executable, in any language, and needs no `skogai` release.
_Avoid_: external, external command, external subcommand, plugin

**Shadowed**:
Said of an extension that exists but cannot be run by its name, because a built-in or a nearer extension has the same name. An extension that is not shadowed is **active**.
_Avoid_: overridden, disabled

**Spec**:
A command's machine-readable description of itself: its arguments, effect, outputs and exit codes.
_Avoid_: manifest, schema (a schema describes one output)

**Effect**:
The most a command can do to the world: read, write or destructive. An extension that does not declare one has an unknown effect, which is not the same as read.
_Avoid_: permission, risk, safety level

**Plugin**:
A package that extends Claude Code, not `skogai`. It ships with `skogai`, and may bring an extension with it.
_Avoid_: using it for an **extension**

### Checking

**Check**:
One question `skogai doctor` asks about the setup, answered ok, warn or fail.
_Avoid_: test, health check

**Verdict**:
The conclusion of something that judges. The doctor's verdict is the worst answer among its checks. A bad verdict is a result, not an error.
_Avoid_: status, outcome

### History

**Run**:
One recorded piece of work with a start and, if it finished, an end.
_Avoid_: job, execution, session

**Outcome**:
How a run ended. A run with no end is **interrupted**.
_Avoid_: status, verdict

**Run log**:
The machine-wide history of runs.
_Avoid_: hub, event log, journal

**Event log**:
The detailed record of what happened inside the sessions of one worktree.
_Avoid_: run log, hub, journal

**Session**:
One conversation with an agent, from opening to closing. Publishing a session adds one run to the run log.
_Avoid_: run, thread

### Who

**Agent**:
The named identity a command acts as, such as `claude` or `goose`. It is always stated and never guessed.
_Avoid_: user, harness (the program the agent runs in)

## Relationships

- A **Command** is exactly one of **Built-in** or **Extension**, and a built-in always wins a shared name
- A **Plugin** may carry **Extensions**; an extension needs no plugin
- The doctor's **Verdict** is the worst of its **Checks**
- A **Run** has one **Outcome** and may have a **Verdict**: a run can be done and still have a bad verdict
- A published **Session** becomes exactly one **Run**; a run does not have to come from a session
- The **Run log** is per machine, an **Event log** is per worktree
