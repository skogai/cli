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

### Without mise (containers, Claude Code cloud sessions)

`scripts/install.sh` downloads a release into `/usr/local` (or `~/.local` when that isn't writable) and checks the archive's sha256 against the release's packslip manifest. It doesn't verify the Sigstore signature; mise does. Running it again is the update.

```sh
curl -fsSL https://raw.githubusercontent.com/skogai/cli/master/scripts/install.sh | sh
```

As the setup script of a Claude Code cloud environment, add `--claude` to also install the agent skill into `~/.claude/skills/skogai` and print `skogai doctor` to the setup log:

```sh
curl -fsSL https://raw.githubusercontent.com/skogai/cli/master/scripts/install.sh | sh -s -- --claude
```

`--version X.Y.Z` pins a release, `--prefix DIR` changes where it goes, `--force` reinstalls. If it installs into `~/.local/bin` and that isn't on `PATH`, add it, and keep it for later shells:

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.profile && . ~/.profile
```

## Commands

All commands support `--json` (`SKOGAI_JSON`), `-q/--quiet`, `-v/--verbose`, and `--color <auto|always|never>`. Stdout is reserved for data/JSON; diagnostics go to stderr.

| Command | Purpose |
| --- | --- |
| `skogai usage` | Print the KDL [usage](https://usage.jdx.dev) CLI spec (with `effect` metadata) |
| `skogai env` | Show resolved SkogAI paths and non-secret settings with source (`env` \| `default`) |
| `skogai doctor [--strict]` | Check SkogAI paths, tools (`mise`, `usage`, `fnox`, `git`), the hub's mise setup (config loaded, `min_version`, tools installed), submodules, the fnox age key and secrets, mise shell activation and `skogai` completions, and extensions (`--strict` exits `3` on required failures) |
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

### Completion and help for extensions (`mount`)

`skogai usage` ends with `mount run="skogai commands --usage"`. Completion runs it at TAB time, so extensions show up with their own flags and args without being in the signed release spec. This is the same mechanism `mise run` uses for tasks. `skogai commands --usage` prints one `cmd <name> { … }` per active extension, taking the first source that declares exactly `cmd <name>`:

1. **Sidecar**: `skogai-<name>.usage.kdl` next to the executable. Static, so it works for any binary.
2. **`#USAGE` header**: a `usage bash` script's own `#USAGE` comments, read statically and re-rooted as `cmd <name>`.
3. **`--usage`**: runs `skogai-<name> --usage` (2s timeout, stdin closed) and reads `cmd <name> { … }` from its stdout.
4. **Bare**: `cmd <name>` with a pass-through `[ARGS]…`.

A spec may set `effect=read|write|destructive` for agents. See `examples/commands/` for one template per source:

```sh
SKOGAI_COMMANDS=$PWD/examples/commands skogai commands --usage
```

A live example, `skogai demo`, is active whenever you are inside this repository: it lives in `.skogai/commands/` (the repo-local commands directory, found with no setup) and prints the arguments and `SKOGAI_*` context it receives. Try `skogai demo --json` or `skogai demo --exit 3; echo $?`.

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
