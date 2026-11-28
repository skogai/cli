# skogai/cli

The single CLI entrypoint for SkogAI (`skogai`), written in Rust with `clap` and `usage-lib`, distributed via [mise](https://mise.jdx.dev) and [packslip](https://packslip.dev).

## Installation

Install through mise's `packslip:` backend (pinned in the SkogAI hub's `.skogai/config/mise.toml`):

```toml
[tools]
"packslip:github.com/skogai/cli" = "latest"
```

```sh
mise install
skogai --help
mise completion zsh --tool skogai   # built from skogai's signed usage spec
man skogai                           # installed automatically from the release man page
mise skills sync                     # links the version-matched skogai agent skill
```

## Commands

All commands support `--json` (`SKOGAI_JSON`), `-q/--quiet`, `-v/--verbose`, and `--color <auto|always|never>`. Stdout is reserved for data/JSON; diagnostics go to stderr.

| Command | Purpose |
| --- | --- |
| `skogai usage` | Print the KDL [usage](https://usage.jdx.dev) CLI spec (with `effect` metadata) |
| `skogai env` | Show resolved SkogAI paths and non-secret settings with source (`env` \| `default`) |
| `skogai doctor [--strict]` | Check SkogAI paths, tools (`mise`, `usage`, `fnox`, `git`), and extensions (`--strict` exits `3` on required failures) |
| `skogai commands` | List built-in and discovered external `skogai-<name>` commands |
| `skogai log runs` | Read append-only JSONL run summaries (`--log` / `SKOGAI_LOG`, default `$SKOGAI_STATE_DIR/run.jsonl`) |
| `skogai log show <id>` | Show a run entry by exact ID or unique prefix |

### Exit Codes

- `0`: success or structured check verdict
- `1`: runtime or tool error
- `2`: usage or argument error
- `3`: policy or `--strict` rejection
- `4`: I/O or apply failure

## External Extensions (`skogai-<name>`)

Any kebab-case executable named `skogai-<name>` can be invoked as `skogai <name> [args...]`. Resolution order (nearest wins; built-ins always win):

1. Directories in `$SKOGAI_COMMANDS` (colon-separated)
2. `$SKOGAI_LOCAL_DIR/commands`, `$SKOGAI_CONFIG_DIR/commands`, `$SKOGAI_SYSTEM_DIR/commands`
3. `PATH`

`skogai` injects unset `SKOGAI_*` context directory variables into the child environment, inherits stdio, and propagates the child's exit code.

## Local Development

Inside this repository, `mise.toml` prepends `./target/debug` to `PATH` so local builds shadow the hub's packslip-installed binary:

```sh
mise run build      # cargo build
mise run test       # cargo test
mise run lint       # cargo fmt --check + cargo clippy --all-targets -- -D warnings
mise run check      # lint + test
mise run usage      # print generated usage KDL spec
mise run manpage    # print generated troff man page
```

Git hooks and checks are configured in [hk.pkl](hk.pkl). Releases are built and signed with Sigstore OIDC via [.github/workflows/release.yml](.github/workflows/release.yml) when a `v*` tag matching `Cargo.toml` is pushed.
