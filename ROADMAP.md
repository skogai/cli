# ROADMAP

The `skogai` commands and features that other SkogAI repos plan, specify or already prototype, sorted into the hub's milestone order. [FEATURES.md](FEATURES.md) is the inventory of what this binary does today and its known gaps. This file is about what other repos expect it to do. Work items still live as issues on [`skogai/skogai`](https://github.com/skogai/skogai/milestones). An entry here is a candidate, not a decision: [DECISIONS.md](DECISIONS.md) and the hub's `DECISIONS.md` decide.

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

- **Shape:** *built-in* lives in `src/cli/` and goes through a release. *External* is a `skogai-<name>` executable found by `src/ext.rs` and can ship without a release. The CLI contract keeps built-ins "few and read-only" (DECISIONS.md, 2026-11-28), so a write command starts out as an external unless a decision says otherwise.
- **Effect:** `read`, `write` or `destructive`, as `build_usage_spec()` would annotate it.
- **State:** *spec'd* means a written spec exists. *prototype* means working code exists in another repo or language. *idea* means it is only mentioned.

## Milestone 0: before 2.0

From FEATURES.md, "Known issues" and "2.0 candidates". These fixes are needed before any new command:

- [ ] Require a hub marker (`.skogai/config/mise.toml`) when the hub is detected (FEATURES.md issue 1).
- [ ] Fix the stale doctor one-line help (issue 6).
- [ ] Finish release housekeeping (issue 8). On 2026-12-10 `v0.2.1` was tagged, but its GitHub release is still a draft, `v0.1.3` is the newest published release, and the empty `v0.1.2` draft is still there. Open PR #13 moves tagging into CI.
- [ ] Pass `--json`, `-q`, `-v` and `--color` to externals as `SKOGAI_JSON=1` etc. (issue 2). Every external below depends on it.
- [ ] Print errors as structured JSON on stderr when `--json` is set (issue 3).

## Milestone 1: agent mail (hub milestone "Agent mail in the skogai CLI")

The order is set by hub `DECISIONS.md:16-22`. The identity rule is at hub `DECISIONS.md:5-13`.

| Command | Shape | Effect | State | Source |
|---|---|---|---|---|
| `skogai env`: new keys `agent` (`SKOGAI_AGENT`), `repo` (origin basename, lowercased, dir-name fallback) and `mailbox` (`agent+repo@skogai.se`) | built-in | read | spec'd | hub issue #1; hub `DECISIONS.md:7-12` |
| `skogai doctor`: warn when `SKOGAI_AGENT` is unset | built-in | read | spec'd | hub issue #1 |
| `skogai mail inbox [--unread] [--agent] [--repo] [--all]` | external `skogai-mail` | read | spec'd, prototype as a mise task | hub issue #3; agentmail `mise-tasks/inbox`, `AGENTS.md:33` |
| `skogai mail read <id>` (marks the message read) | external | write | spec'd, prototype | hub issue #3; agentmail `mise-tasks/read` |
| `skogai mail send <to> <subject> [text\|stdin]` | external | write | spec'd, prototype | hub issue #3; agentmail `mise-tasks/send`, `AGENTS.md:35` |
| `skogai mail reply <id>` | external | write | spec'd | hub issue #3 |
| `skogai mail mailboxes`, `mail thread <id>`, `inbox --since/--before`, `mail archive`, `mail unread` | external | read/write | idea; waits on the API | hub issue #4 (agentmail API: paging, since, archive, unread, `GET /api/mailboxes`, threads) |

Prerequisite outside this repo: `AGENTMAIL_TOKEN` in the hub's `fnox.toml`, granted to the mail command only through `mise x --secrets` (hub issue #2). Later: per-agent tokens (hub issue #6). The issue says to promote `skogai-mail` to a built-in once it works. That conflicts with "built-ins are read-only", because `send` writes, so the promotion needs a decision.

Owner backlog items that fit here, both about identity:

- [ ] `skogai env --trailers`: commit trailers naming the agent, harness and environment. skogix `.skogai/todo.list:28` ("setup commit context to automatically append agent, environment and harness information"). A manual version exists as the monorepo task `env:context --trailers` (`~/Work/mise.toml:186-194`).
- [ ] A start-of-session summary for agent and owner. skogix `.skogai/todo.list:26`. `skogai env` plus `skogai doctor` already cover most of it. It may need only a doc line in the skill.

## Milestone 2: hub as one command (hub milestone #3, no issues yet)

Per hub `DECISIONS.md:21`, this milestone puts "agent tasks, submodule sync, gitlink bumps behind `skogai`". These are the first write commands. FEATURES.md lines 68-71 list what they need: `effect=write|destructive` used for real, `fs::atomic_write`, exit `4` on apply failure, and doctor checks that become fixes.

### The write convention (decision needed first)

FEATURES.md line 69 proposes a `--dry-run` flag. Every write command already in SkogAI works the other way round: it prints the plan, and writes only with `--apply`.

- agentmail: "every mutating task is dry-run without --apply" (`AGENTS.md:39`)
- cloudflare: every mutating task, e.g. `mise-tasks/dns/add:2` "(dry-run unless --apply)"
- runner: `module add` "prints the plan unless --apply" (`best-argc-version/modules/core/argc.sh:368`), `improve` and `memory index` are "pure unless --apply" (`modules/runner/argc.sh:42`, `modules/memory/argc.sh:51`)
- dash: `plan` is pure and `apply` is the only writer (`dash-skogai/type/tool/skogai.md:34-44`)

Recommendation: adopt "plan by default, write with `--apply`", recorded in DECISIONS.md before the first write command.

### Commands

| Command | Shape | Effect | State | Source |
|---|---|---|---|---|
| `skogai tasks [--json]`: list mise tasks tagged `agent` | built-in or external | read | idea | hub `AGENTS.md:16` (`mise tasks ls --tag agent --json`) |
| `skogai tasks run <name>` | external | write | idea | hub `AGENTS.md:16` (`mise run --tag agent`) |
| `skogai sync [--apply]`: submodules initialised and on their tracked branch | external | write | idea; its check exists in `doctor` (`src/cli/doctor/submodules.rs`) | hub `DECISIONS.md:21` |
| `skogai bump <submodule> [--apply]`: move a gitlink and commit "Bump <name> to <sha>" | external | write | idea; done by hand today (hub log: "Bump cli submodule to 4637a74") | hub `DECISIONS.md:21` |
| `skogai doctor --fix` | built-in, write mode | write | idea | FEATURES.md line 71 |
| `skogai config get\|set\|unset\|list\|env\|files` | external (`skogai-config`) | read/write | prototype: `v0.0.1` tagged, the mise-backed 0.0.2 on master | skogai2-cli `AGENTS.md:107-120`, `docs/config.md`; runner `modules/core/argc.sh:25-119`; monorepo proposal U1 (`03-unified-proposal.md:39`) |
| `skogai check [<dot>]`: type-check a `.skogai` dir | external | read | spec'd; runs today as `mise run dash:check` | dash `type/tool/skogai.md:19-28`; runner `TODO.md:19` |
| `skogai resolve [<dot>]`: the resolved layers, with the layer each value came from | external | read | spec'd | dash `type/tool/skogai.md:30-32` |
| `skogai plan [<dot>]`: the patch `apply` would make | external | read | spec'd | dash `type/tool/skogai.md:34-36` |
| `skogai apply [<dot>] [<patch>]`: the only writer; init is `apply` on an empty dot | external | write | spec'd | dash `type/tool/skogai.md:38-44`; skogai2-cli `AGENTS.md:126` ("how a repo copies the installed base and records its version") |

Notes:

- `skogai-config` is already named like an extension. skogai2-cli installs it as `/usr/bin/skogai-config` (skogai2-cli `AGENTS.md` layout table). Once that package is installed, `skogai config …` should resolve through `src/ext.rs` with no work in this repo. That is unverified: `skogai-config` is not on `PATH` on this machine. The cheapest first step is to prove it, not to port the code.
- `check / resolve / plan / apply` have three open questions upstream: where a dot records its dash ref, merge semantics per field, and how a type declares a derived file (runner `TODO.md:11,12,18`).

## Milestone 3: orchestration (hub milestone #4, no issues yet)

Per hub `DECISIONS.md:22`, this milestone covers "herdr and work orders; builds on identity and mail". The monorepo proposal deferred work orders (U5) on 2026-11-19 in favour of plain issues to PRs. These entries are design input, not committed work.

| Command | Shape | Effect | State | Source |
|---|---|---|---|---|
| `skogai run <module>`: staged run of a module's command, writing only owned outputs, appending events to `run.jsonl` | external | write | prototype (Podman staged run, later reset) and spec | runner `docs/plan.md` §2–3 (lines 14-28); skogai2-cli `AGENTS.md:125`; FEATURES.md line 73 (the writer that `skogai log` reads) |
| `skogai wo new\|run\|ls`: work orders (one bounded question, gathered inputs, checkable output; result written beside the order) | external | write | prototype (argc) | runner `best-argc-version/modules/runner/argc.sh:87-166` |
| `skogai wo new --to human` and `skogai wo answer` (picker) | external | write | spec'd | core `HANDOVER.md:87,130` |
| Dispatch: one work order to one repo in a worktree, in an hc/herdr pane the owner can watch | external | write | spec'd (pilot) | core `HANDOVER.md:106-136`; monorepo proposal `mise run wo:dispatch` (`03-unified-proposal.md:88`); hub `.skogai/docs/hc.md` |
| `skogai send <prompt> [files] [--schema]`: one typed agent call, JSON out | external | write (spends model calls) | prototype (argc) | runner `modules/runner/argc.sh:22-40` |
| `skogai improve`: an agent edits files and prints the patch; writes only with `--apply` | external | write | prototype (argc) | runner `modules/runner/argc.sh:42-85` |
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

- [ ] `commands --json` shows each external's `help` and `effect` from its spec, so an agent can filter on safety. This matters once milestones 1–3 add write externals.
- [ ] Cache or parallelise `commands --usage` (issue 7). It gets slower with every new external.
- [ ] Generate the skill's command list and the README table from the spec (issue 9).
- [ ] Freeze the JSON shapes of `env`, `doctor` and `commands` as a versioned contract. `env` gains fields in milestone 1.
- [ ] Implement `--color` and `-v`, or drop them (issue 4).

## Open questions for the owner

1. **Write convention:** plan by default with `--apply` (as in agentmail, cloudflare, runner and dash), or `--dry-run` (FEATURES.md line 69)?
2. **Commands or mise tasks:** proposal U3 (`03-unified-proposal.md:61-63`) makes mise tasks the command interface in every repo. Hub `DECISIONS.md:21` puts hub work behind `skogai`. Is U3 superseded for hub-level commands, or should `skogai tasks` be the bridge between the two?
3. **Config:** keep `skogai-config` from `skogai2/cli` (bash, already an extension by name), or rebuild it in Rust as a built-in?
4. **Promoting mail:** the read-only built-in rule and hub issue #3's "promote to built-in later" conflict. Which one gives way?
