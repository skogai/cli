---
name: skogai-modules
description: Make, change or convert a skogai module, the argc script behind a `skogai <name>` command. Use when adding a skogai command, turning a script or a folder of verbs into a module, adding options, choices or completion to one, or when `skogai module check` reports a finding.
---

# skogai modules

A module is one argc script, `skogai-<name>`, in a `commands/` directory. Its comment tags are its manifest: they define the commands, validate the input, and produce help, completion and `effect`. You write the tags and the work; argc does the rest.

Not a module: a command that hands its arguments to another program's CLI (the hub's `skogai-hub` and `skogai-fj`), or one in another language. Those keep their own parser and ship a usage spec; see the `skogai` skill.

## Make one

```sh
skogai module new <name> --dir <commands-dir>   # script and usage sidecar
# edit the script
skogai module kdl --write <name>                # after every change to a tag
skogai module check <name>                      # must say: no findings
shellcheck <commands-dir>/skogai-<name>
```

Always pass `--dir`: without it the module lands in `$SKOGAI_CONFIG_DIR/commands`, the live hub, even when you are in another repo or a worktree. For a repo's own command use `.skogai/commands`. `kdl` and `check` also take a path with a slash in it, which is the safe form in a worktree: `skogai module check ./config/commands/skogai-<name>`.

Commit the script and its `skogai-<name>.usage.kdl` together. Never edit the sidecar by hand.

## The pattern

```bash
# @cmd Print one note
# @meta effect read
# @arg name![`_choice_note`]    File name without .md
show() {
    cat "$(notes_dir)/$argc_name.md"
}

# The file names without .md.
_choice_note() {
    find "$(notes_dir)" -maxdepth 1 -name '*.md' -printf '%f\n' | sed 's/\.md$//' | sort
}
```

Because the choices are validated, `show` needs no "does it exist" check, and a wrong name gets an error that lists the right ones.

1. **Let the tags do it.** Never hand-write parsing, required checks, closed sets of values or usage errors.

   | Need | Tag |
   | --- | --- |
   | Required, optional, many | `name!`, `name`, `name*` |
   | Fixed values | `--level[low\|high]` |
   | Computed values, validated | `` name![`_choice_x`] `` |
   | Computed values, only suggested | `` --tag[?`_choice_x`] `` |
   | Default | `--limit=50` |
   | A flag on every command | `@meta inherit-flag-options`, and the `@flag` above the first `@cmd` |
   | Tools it needs | `@meta require-tools jq,git`, on the script or one command |
   | Proof that it works here | `@meta check <args>`, on the script: a quick read-only command line of its own, without its name, that exits 0 when it does. `skogai mcp` offers a command only while it passes |
   | Settings | `@env SKOGAI_<NAME>_<KEY>=default` |

2. **Validate by default.** Use the `?` form only when a value that is not listed yet is legitimate, such as a new tag.
3. **Choice functions print plain values,** one per line, and nothing else to stdout. They run on every TAB and every validation: read-only and fast. Add `<tab>description` only when the value does not speak for itself.
4. **Say the effect.** `@meta effect read|write|destructive` on every command. Without it agents have to ask before running it.
5. **Load inside commands, not at the top level.** The whole script also runs for `--help`, TAB and rejected input. Put shared setup in a function that commands and choice functions call.
6. **Keep the last lines as generated.** They turn argc's exit codes into skogai's: 2 for a rejected command line and for no command at all.
7. **Exit codes:** 0 ok, 1 tool or runtime error, 2 usage, 3 rejected by policy or `--strict`, 4 write failure. Data goes to stdout, everything else to stderr.
8. **`install` is special:** `skogai update` runs `skogai <name> install` for every module that has it, so it must be safe to run again.

Data files go in a folder `<name>/` beside the script. Find it with `dirname "$(readlink -f "${BASH_SOURCE[0]}")"`.

## Traps

- ``--x=80[`fn`]`` is read as a literal default. A default and computed choices cannot be combined; set the default in the function.
- A command named like a bash builtin (`read`, `test`, `printf`) replaces it. Name the function `read_`; the command is still `read`. Do the same for a program the script itself calls, such as `ls_`.
- argc 1.25 does not apply a flag's `$SKOGAI_JSON` binding. Read `${argc_json:-${SKOGAI_JSON:-}}`. `skogai --json <name>` sets it to 1; `-q`, `-v` and `--color` come as `SKOGAI_QUIET`, `SKOGAI_VERBOSE` and `SKOGAI_COLOR`. One that is off is unset.
- Any line that starts with `# @` is a tag, also in a heredoc.
- `argc --argc-eval "$0"` fails after a `cd` when `$0` is relative, so do not `cd` at the top level.
- Unset `argc_*` are really unset: under `set -u` write `${argc_x:-}`. An array is fine as `"${argc_xs[@]}"`.
- `"${argc_dry_run:+--dry-run}"` passes an empty argument when the flag is off, and shellharden adds those quotes on commit. Pass optional flags on through an array: `[[ -z ${argc_dry_run:-} ]] || flags+=(--dry-run)`. Test the command without its flags too.

When unsure what a tag does, run `argc --argc-eval ./skogai-<name> <args>` and read the bash it prints.

## Test it

In the hub, tests are `.skogai/tests/skogai-<name>.test.sh`: plain bash, with stubs for other programs in a temporary `PATH` directory and a temporary folder for data. Cover what the command does and its exit codes, not argc's parsing. Where `argc` is a mise shim and the test shrinks `PATH`, link the binary from `mise which argc`.

Then try it for real:

```sh
./skogai-<name>; echo $?                    # help on stderr, 2
./skogai-<name> <cmd> wrong-value; echo $?  # lists the valid values, 2
skogai __complete argc --module <name> -- skogai <name> <cmd> ""   # what TAB offers
```

## Convert an existing command

1. Keep its tests and get them passing first; they are the contract.
2. Replace only parsing and dispatch with tags. Move the working code over unchanged.
3. Run the same tests, and compare old and new output on real data.
4. Then delete what argc now covers: existence checks, usage messages, the hand-written `.usage.kdl`.

A folder of verbs becomes one script with one function per verb, and its data stays in `<name>/`.
