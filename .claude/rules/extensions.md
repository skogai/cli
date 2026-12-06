---
paths:
  - "src/ext.rs"
  - "src/extspec.rs"
  - "src/cli/commands.rs"
  - "examples/commands/**"
  - ".skogai/commands/**"
---

# Extensions

- Built-ins and `RESERVED_COMMANDS` always win; names must match `^[a-z][a-z0-9-]*$`.
- Externals never enter `build_usage_spec()`; they reach completion only via the `mount` (`skogai commands --usage`).
- A spec source is accepted only if it declares exactly one `cmd <name>`; anything else falls through. Keep that guard.
- `commands --usage` runs at every TAB: no network, no writes, and keep the 2s `--usage` timeout.
- `examples/commands/*` are test fixtures; change them together with `tests/cli.rs`.

Discovery, injection and spec sources: `.skogai/docs/extensions.md`.
