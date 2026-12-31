---
type: decision
status: accepted
date: 2026-12-31
deciders: [skogix]
supersedes: [argc-for-bash-extensions, modules-are-argc-scripts]
superseded_by: []
concerns: []
---

# SkogAI argc Module Framework

SkogAI adopts a **Stable Rust Kernel + argc Module Framework + Unix tools** architecture. The compiled `skogai` binary stays small and stable, while bash modules get a shared stdlib, layered settings, live KDL translation, contract tests, and lifecycle tooling shipped beside the binary.

## Rust kernel (`skogai`)

The Rust binary owns only what must be compiled, fast, and trusted:

- **Context and named layers** (nearest wins): `env` (`$SKOGAI_COMMANDS`), `local` (`$SKOGAI_LOCAL_DIR/commands`), `config` (`$SKOGAI_CONFIG_DIR/commands`), `system` (`$SKOGAI_SYSTEM_DIR/commands`), `path` (`$PATH`), and `shipped` (`<exe_dir>/modules`, with dev fallback `<CARGO_MANIFEST_DIR>/modules`).
- **Single-file and folder module discovery** in `commands/` and `modules/` directories: `<dir>/skogai-<name>` (single-file) and `<dir>/<name>/skogai-<name>` or `<dir>/<name>/argc.sh` (folder, preferring `skogai-<name>` when both exist). `PATH` continues to discover `skogai-<name>` executables only.
- **Execution environment injection**: `SKOGAI_MODULE`, `SKOGAI_MODULE_DIR` (`<dir>/<name>` for folder modules or when a sibling `<name>/` directory exists, else `<dir>`), and `SKOGAI_LIB` (`<exe_dir>/lib`, with dev fallback `<CARGO_MANIFEST_DIR>/lib`), alongside the context and global flag variables.
- **Allowlisted `skogai.env` loading**: reads `system`, `config`, and `local` `skogai.env` files (nearest wins; caller environment always wins) under a strict key allowlist (`^SKOGAI_[A-Z0-9]+_[A-Z0-9_]+$`) that blocks core and reserved variables (`SKOGAI_LOCAL_DIR`, `SKOGAI_CONFIG_DIR`, `SKOGAI_STATE_DIR`, `SKOGAI_SYSTEM_DIR`, `SKOGAI_COMMANDS`, `SKOGAI_LOG`, `SKOGAI_JSON`, `SKOGAI_QUIET`, `SKOGAI_VERBOSE`, `SKOGAI_COLOR`, `SKOGAI_AGENT`, `SKOGAI_LIB`, `SKOGAI_MODULE`, `SKOGAI_MODULE_DIR`, and `SKOGAI_ARGC_*`). Repo configs cannot hijack `PATH` or kernel wiring.
- **Cached live `argc -> KDL`**: `extspec` translates argc scripts via `argc --argc-export` into usage KDL on demand, cached by canonical path, mtime, and size under `${XDG_CACHE_HOME:-$HOME/.cache}/skogai/kdl/`. Fresh `.usage.kdl` sidecars are still honoured when present (and used as fallback when `argc` is absent), ending mandatory sidecars for argc modules.
- **Core built-ins**: `env`, `doctor`, `commands`, `help`, `usage`, `update`, `plugin`, `events`, and `log` (plus internal `__complete` and `manpage`). Non-bash or passthrough CLI wrappers (`skogai-hub`, `skogai-fj`, etc.) remain foreign extensions with their own parser and usage spec.

## Shipped stdlib (`lib/`) and framework modules (`modules/`)

Release archives ship `lib/` and `modules/` alongside `plugins/` and the binary:

- **`lib/module.sh`**: sourced in one line by argc modules (`source "${SKOGAI_LIB:?run via skogai}/module.sh"`). Provides `skogai_exec` (replacing the 5-line exit-code boilerplate), `skogai_is_json`, `skogai_die` (with compact JSON errors on stderr under `--json`/`SKOGAI_JSON`), `skogai_data_dir`, `skogai_atomic_write`, reusable validators (`skogai_valid_int`, `skogai_valid_name`), and `skogai_require_secrets`.
- **`lib/runtime.sh`**: shared layer, discovery, config-allowlist, and KDL helpers (`skogai_context`, `skogai_layers`, `skogai_modules`, `skogai_module_path`, `skogai_is_argc`, `skogai_config_file`, `skogai_config_key`, `skogai_config_read`), with self-contained `lib/effects.jq` and `lib/argc-to-usage.jq`.
- **`lib/test/{helper.bash,contract.bats}`**: isolated git-repo `bats` harness and shared module contract tests.
- **`modules/skogai-config`**: manages `@env SKOGAI_<MOD>_*` settings across `local`, `config`, and `system` `skogai.env` files (`ls`, `get`, `set`, `unset`, `files`, `env`).
- **`modules/skogai-module`**: module lifecycle tooling (`ls`, `show`, `which`, `env`, `new` including `--folder`, `check`, `test`, `sandbox`, `add`, `diff`, `build`, `kdl`).

## Manifest protocol and write convention

- A module's argc tags are its manifest: `@meta version`, `@meta effect` (`read|write|destructive`), `@meta require-tools`, `@meta require-secrets`, `@meta requires` (module dependencies whose `tests/contract.bats` also run under `skogai module test`), `@meta check` (fast read-only health check), and `@env SKOGAI_<MOD>_*` for typed settings.
- Write commands follow [write-commands-write-when-run](write-commands-write-when-run.md): they write when run, `--dry-run` previews changes, and there is no `--apply` gate.

See [`.skogai/docs/module-framework.md`](../../docs/module-framework.md) for the reference guide and [`skills/skogai-modules/SKILL.md`](../../../skills/skogai-modules/SKILL.md) for the authoring skill.
