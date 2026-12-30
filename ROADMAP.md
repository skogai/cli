# ROADMAP

The `skogai` commands and features that other SkogAI repos plan, specify or already prototype, sorted into the hub's milestone order. [FEATURES.md](FEATURES.md) is the inventory of what this binary does today and its known gaps. This file is about what other repos expect it to do. Work items still live as issues on [`skogai/skogai`](https://github.com/skogai/skogai/milestones). An entry here is a candidate, not a decision: the [decisions](.skogai/knowledge/decisions/) here and in the hub decide.

Collected 2026-12-10 from the sources below. Every claim was read in a source file; nothing was run. A `file:line` reference is relative to its repo at the commit listed.

| Short name | Repo | Commit | Why it was read |
|---|---|---|---|
| hub | `skogai/skogai` (`~/skogai`) | `54fac3f` | Roadmap order, identity, issues #1–#6 |
| agentmail | `skogai/agentmail` (hub submodule) | `02144d6` | Mail API and the mise tasks `skogai mail` replaces |
| cloudflare | `skogai/cloudflare` (hub submodule) | `2eb9c72` | Write convention used by its 30+ tasks |
| skogai2-cli | `skogai2/cli` | `02d4327` | Bash/argc rework: config, runner, base |
| runner | `skogai2/skogai-runner` | `15c5bd4` | Module, memory, type, work order and journal commands |
| dash | `skogai2/skogai` (`dash-skogai/`) | `d836c2e` | `check / resolve / plan / apply` spec |
| core | `skogai2/core` | `02619f3` | `repo`, `queue`, `marketplace`, `tools`, dispatch design |
| config | `skogai2/config` | `c57e884` | Health checks and testbox |
| skogix | `skogai/skogix` | `c34bf34` | The owner's backlog (`.skogai/todo.list`) |
| skogpunk | `skogai2/skogpunk` | `b942ff3` | `skogai quest` |
| monorepo | `skogai/monorepo` | `6aed3f7` | Pathfinder unified proposal (`doc/pathfinder-2026-11-14/03-unified-proposal.md`) |

Also scanned, with nothing found that belongs in the CLI: `podman`, `harness`, `skogai-jq`, `skogai-events` (it reads `skogai config` but adds nothing to it, `CONFIG.md:95-96`), `skogfleet` and `dot-skogai` (quiet archive).

## How to read an entry

- **Shape:** *built-in* lives in `src/cli/` and goes through a release. *External* is a `skogai-<name>` executable found by `src/ext.rs` and can ship without a release. Built-ins are few, and since 2026-12-11 they may write when they declare an `effect` (`built-ins-may-write-doctor-fix-is-next`).
- **Effect:** `read`, `write` or `destructive`, as `build_usage_spec()` would annotate it.
- **State:** *spec'd* means a written spec exists. *prototype* means working code exists in another repo or language. *idea* means it is only mentioned.

## Milestone 0: before 2.0 (do first)

From FEATURES.md, "Known issues" and "2.0 candidates". These fixes are needed before any new command:

- [x] Require a hub marker (`.skogai/config/mise.toml`) when the hub is detected (FEATURES.md issue 1). Fixed in 0.3.2.
- [x] Fix the stale doctor one-line help (issue 6). Fixed in 0.5.0.
- [ ] Finish release housekeeping (issue 8). All that is left is the empty `v0.1.2` draft release, which the owner has to delete. Every version from `v0.2.1` to `v0.5.0` is published, and CI tags releases.
- [x] Pass `--json`, `-q`, `-v` and `--color` to externals as `SKOGAI_JSON=1` etc. (issue 2). Done in 0.18.0.
- [ ] Print errors as structured JSON on stderr when `--json` is set (issue 3).

## Done: `skogai doctor --fix`

Built in 0.15.0; what it fixes is in `.skogai/docs/doctor.md`. Left out of the first pass: creating the SkogAI dirs (a missing one is `ok`) and writing the completion file, whose path depends on the shell and still needs a decision.

## Milestone 1: agent mail (hub milestone "Agent mail in the skogai CLI")

**Active, not fully realized.** Real mail through agentmail was parked on 2026-12-11 and taken off hold on 2026-12-14 (the hub's `agent-mail-is-off-hold`). A way for agents and the owner to talk through the CLI is still wanted, but its shape is open. The entries below are kept as input for it.

The order is set by hub decision `roadmap-bootstrap-first`. The identity rule is at hub decision `agent-mail-identity`.

| Command | Shape | Effect | State | Source |
|---|---|---|---|---|
| `skogai env`: new keys `agent` (`SKOGAI_AGENT`), `repo` (origin basename, lowercased, dir-name fallback) and `mailbox` (`agent+repo@skogai.se`) | built-in | read | spec'd | hub issue #1; hub decision `agent-mail-identity` |
| `skogai doctor`: warn when `SKOGAI_AGENT` is unset | built-in | read | spec'd | hub issue #1 |
| `skogai mail inbox [--unread] [--agent] [--repo] [--all]` | external `skogai-mail` | read | spec'd, prototype as a mise task | hub issue #3; agentmail `mise-tasks/inbox`, `AGENTS.md:33` |
| `skogai mail read <id>` (marks the message read) | external | write | spec'd, prototype | hub issue #3; agentmail `mise-tasks/read` |
| `skogai mail send <to> <subject> [text\|stdin]` | external | write | spec'd, prototype | hub issue #3; agentmail `mise-tasks/send`, `AGENTS.md:35` |
| `skogai mail reply <id>` | external | write | spec'd | hub issue #3 |
| `skogai mail mailboxes`, `mail thread <id>`, `inbox --since/--before`, `mail archive`, `mail unread` | external | read/write | idea; waits on the API | hub issue #4 (agentmail API: paging, since, archive, unread, `GET /api/mailboxes`, threads) |

Prerequisite outside this repo: `AGENTMAIL_TOKEN` in the hub's `fnox.toml`, granted to the mail command only through `mise x --secrets` (hub issue #2). Later: per-agent tokens (hub issue #6). The issue says to promote `skogai-mail` to a built-in once it works. Since built-ins may now write (`built-ins-may-write-doctor-fix-is-next`), that is allowed.

Owner backlog items that fit here, both about identity:

- [ ] `skogai env --trailers`: commit trailers naming the agent, harness and environment. skogix `.skogai/todo.list:28` ("setup commit context to automatically append agent, environment and harness information"). A manual version exists as the monorepo task `env:context --trailers` (`~/Work/mise.toml:186-194`).
- [ ] A start-of-session summary for agent and owner. skogix `.skogai/todo.list:26`. `skogai env` plus `skogai doctor` already cover most of it. It may need only a doc line in the skill.

## Milestone 2: hub as one command (hub milestone #3, no issues yet)

Per hub decision `roadmap-bootstrap-first`, this milestone puts "agent tasks, submodule sync, gitlink bumps behind `skogai`". These are the first write commands. FEATURES.md lines 68-71 list what they need: `effect=write|destructive` used for real, `fs::atomic_write`, exit `4` on apply failure, and doctor checks that become fixes.

### The write convention

Decided in `write-commands-write-when-run`: normal commands write when they are run, with no `--apply` gate. The mise tasks in agentmail, cloudflare and runner use `--apply`. Their rebuilt `skogai` commands drop it.

### Commands

| Command | Shape | Effect | State | Source |
|---|---|---|---|---|
| `skogai tasks [--json]`: list mise tasks tagged `agent` | built-in or external | read | idea | hub `AGENTS.md:16` (`mise tasks ls --tag agent --json`) |
| `skogai tasks run <name>` | external | write | idea | hub `AGENTS.md:16` (`mise run --tag agent`) |
| `skogai sync`: submodules initialised and on their tracked branch | external | write | idea; its check exists in `doctor` (`src/cli/doctor/submodules.rs`) | hub decision `roadmap-bootstrap-first` |
| `skogai bump <submodule>`: move a gitlink and commit "Bump <name> to <sha>" | external | write | idea; done by hand today (hub log: "Bump cli submodule to 4637a74") | hub decision `roadmap-bootstrap-first` |
| `skogai doctor --fix` | built-in, write mode | write | done, 0.15.0 | FEATURES.md line 71 |
| `skogai config get\|set\|unset\|list\|env\|files` | Rust, shape open | read/write | prototype in bash, to be rebuilt in Rust (`prototypes-are-rebuilt-in-rust`; 2026-12-29: that record was dropped by skogix on review): `v0.0.1` tagged, the mise-backed 0.0.2 on master | skogai2-cli `AGENTS.md:107-120`, `docs/config.md`; runner `modules/core/argc.sh:25-119`; monorepo proposal U1 (`03-unified-proposal.md:39`) |
| `skogai check [<dot>]`: type-check a `.skogai` dir | external | read | spec'd; runs today as `mise run dash:check` | dash `type/tool/skogai.md:19-28`; runner `TODO.md:19` |
| `skogai resolve [<dot>]`: the resolved layers, with the layer each value came from | external | read | spec'd | dash `type/tool/skogai.md:30-32` |
| `skogai plan [<dot>]`: the patch `apply` would make | external | read | spec'd | dash `type/tool/skogai.md:34-36` |
| `skogai apply [<dot>] [<patch>]`: the only writer; init is `apply` on an empty dot | external | write | spec'd | dash `type/tool/skogai.md:38-44`; skogai2-cli `AGENTS.md:126` ("how a repo copies the installed base and records its version") |

Notes:

- `skogai config` is rebuilt in Rust, not adopted from bash (`prototypes-are-rebuilt-in-rust`). The bash `skogai-config` and its `docs/config.md` are the spec for the port. 2026-12-29: that record was dropped by skogix on review; the plan for `skogai config` stays until decided separately.
- `check / resolve / plan / apply` have three open questions upstream: where a dot records its dash ref, merge semantics per field, and how a type declares a derived file (runner `TODO.md:11,12,18`).

## Milestone 3: orchestration (hub milestone #4, no issues yet)

Per hub decision `roadmap-bootstrap-first`, this milestone covers "herdr and work orders; builds on identity and mail". The monorepo proposal deferred work orders (U5) on 2026-11-19 in favour of plain issues to PRs. These entries are design input, not committed work.

**A first version of work orders and dispatch is in the hub since 2026-12-30** ([skogai/skogai#51](https://github.com/skogai/skogai/pull/51)), as two external commands. A task is a GitHub issue in the repo that owns the work, and its label and assignee are its whole state (hub decision `tasks-are-github-issues-in-the-owning-repo`). The format and the states are in the hub's `config/projects/README.md`.

- `skogai project ls|show`: the projects, one JSON file each, with their open tasks.
- `skogai task new|ls|start|report`: create a task, list the open ones, start a worker on an approved one, and hand it back with a report.

Still missing, per that decision: work that spans repos, starting tasks by themselves, agents in the cloud, and a view in the dashboard.

| Command | Shape | Effect | State | Source |
|---|---|---|---|---|
| `skogai run <module>`: staged run of a module's command, writing only owned outputs, appending events to `run.jsonl` | external | write | prototype (Podman staged run, later reset) and spec | runner `docs/plan.md` §2–3 (lines 14-28); skogai2-cli `AGENTS.md:125`; FEATURES.md line 73 (the writer that `skogai log` reads) |
| `skogai wo new\|run\|ls`: work orders (one bounded question, gathered inputs, checkable output; result written beside the order) | external | write | first version in the hub as `skogai task new\|start\|ls`: the order is an issue with its reason, result and checks, and the report is a comment on it. Missing: gathered inputs. The `wo` prototype (argc) stays as input | hub `config/commands/skogai-task`, `config/projects/README.md`; runner `best-argc-version/modules/runner/argc.sh:87-166` |
| `skogai wo new --to human` and `skogai wo answer` (picker) | external | write | spec'd, not built. `skogai task report` hands a task to a person with the label `ready-for-human`; the answer is given on the issue by hand | core `HANDOVER.md:87,130` |
| Dispatch: one work order to one repo in a worktree, in an hc/herdr pane the owner can watch | external | write | first version in the hub as `skogai task start <project>#<n>`: only an approved task, a git worktree and an `hc` terminal of its own, at most two workers at once. Missing: tasks that start by themselves, work that spans repos, agents in the cloud | hub `config/commands/skogai-task`, `config/projects/README.md`; core `HANDOVER.md:106-136`; monorepo proposal `mise run wo:dispatch` (`03-unified-proposal.md:88`); hub `.skogai/docs/hc.md` |
| `skogai send <prompt> [files] [--schema]`: one typed agent call, JSON out | external | write (spends model calls) | prototype (argc) | runner `modules/runner/argc.sh:22-40` |
| `skogai improve`: an agent edits files and prints the patch | external | write | prototype (argc) | runner `modules/runner/argc.sh:42-85` |
| `skogai journal prompts\|harvest`: read a session journal back, and pick out decisions, todos and learnings | external | read / write | prototype (argc) | runner `modules/runner/argc.sh:169-230` |
| `skogai agent <name> [cmd]`: one launcher that runs an agent as its own unix user with one env allowlist | external | write | spec'd | monorepo proposal U2 (`03-unified-proposal.md:46-53`) |

## Milestone 4: backlog (no milestone)

These are mentioned in older or retired generations. Each needs a reason to come back before it is built.

| Command | Shape | State | Source | Note |
|---|---|---|---|---|
| `skogai module ls\|show\|check\|add\|diff\|new\|test\|env\|command\|update` | external | prototype (argc, frozen) | runner `modules/core/module.md` command table; `modules/core/argc.sh:138-414`; `TODO.md:40` (`update`) | Overlaps the extension model: `skogai commands` already finds and describes `skogai-<name>`. Decide whether a module is just an extension with a spec. |
| `skogai memory ls\|stale\|new\|index` | external | prototype (argc, frozen) | runner `modules/memory/argc.sh:15-56` | Competes with claude-mem and native memory. |
| `skogai type check\|ls`: JSON-Schema check of frontmatter | external | prototype (argc, frozen) | runner `modules/type/argc.sh:20-52` | Overlaps `skogai check` (milestone 2). |
| `skogai repo list\|known\|show\|status` | external | prototype (argc) | core `.skogai/modules/repo/argc.sh:11-33` | Proposal U4 makes `mani.yaml` the only registry (`03-unified-proposal.md:72-74`), so a port would wrap `mani`, not gita. |
| `skogai repo workon\|review\|issue\|pr\|digest\|add\|update` | external | stubs | core `Argcfile.sh:30-96` | `workon` (worktree plus seeded context) is the local dispatch backend in core `HANDOVER.md:122`. |
| `skogai queue [mcp]` | — | stub | core `Argcfile.sh:57-79` | No spec. Drop unless someone states its intent. |
| `skogai marketplace update`, `skogai tools claude\|codex\|wt …` | — | stubs | core `Argcfile.sh:101-171` | Thin wrappers over the `claude`, `codex` and `wt` CLIs. Likely drop. |
| `skogai health`: run every `<group>/health` and print `ok`/`FAIL` lines | fold into `doctor` | prototype (bash, active) | config `bin/health:1-15` | Better as doctor checks or a doctor check source than as a new command. skogix `todo.list:36` wants it to report to the agent, or at most once a day. |
| `skogai doctor` in a throwaway container | dev task | prototype | config `bin/testbox:2-12`; this repo's `mise run` container smoke task (`mise.toml:43-45`) | Already covered here for the CLI itself. |
| `skogai quest` | external | idea | skogpunk `HANDOVER.md:30` | Game bridge; `skogai run/deploy/status` in skogpunk's `design/` are mock-ups, not specs. Park. |

Owner backlog items checked and not placed in the CLI: forgejo setup, atuin threads, skillshare, and LM Studio server autostart (hub `.skogai/todo.list:1-6`). They are environment setup, not commands.

## Contract hardening (any milestone)

From FEATURES.md lines 75-82. These make new commands cheap and safe for agents:

- [x] `commands --json` shows each external's `description` and `effect` from its spec, so an agent can filter on safety (0.5.0).
- [x] Parallelise `commands --usage` (issue 7, 0.5.0).
- [x] Generate the skill's command list and the README table from the spec (issue 9, 0.5.0).
- [ ] Freeze the JSON shapes of `env`, `doctor` and `commands` as a versioned contract. Their JSON Schemas are in the spec since 0.5.0. `env` gains fields in milestone 1.
- [ ] Implement `--color` and `-v`, or drop them (issue 4).

## Open questions for the owner

The questions on the write convention, config and promoting mail were answered on 2026-12-11 and are recorded in the [decisions](.skogai/knowledge/decisions/).

1. **Mise tasks as commands:** proposal U3 (`03-unified-proposal.md:61-63`) makes mise tasks the command interface in every repo, and hub decision `roadmap-bootstrap-first` puts hub work behind `skogai`. The owner asked "make mise tasks into commands as well?" One way to do that: `skogai` lists mise tasks tagged `agent` as commands (`skogai <task>` runs `mise run <task>`). They would get completion from the task's usage spec through the same mount that externals use. This is open until the owner confirms the shape.
