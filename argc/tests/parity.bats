#!/usr/bin/env bats
# The argc edition against the Rust binary: same stdout, same exit code.
load helper

# Run the same arguments through both and compare stdout and status.
same() {
    local rust argc rust_status argc_status
    rust="$("$RUST" "$@" 2>/dev/null)" && rust_status=0 || rust_status=$?
    argc="$(skogai "$@" 2>/dev/null)" && argc_status=0 || argc_status=$?
    [[ $rust_status == "$argc_status" ]] || { echo "skogai $*: exit rust=$rust_status argc=$argc_status" && return 1; }
    diff <(printf '%s\n' "$rust") <(printf '%s\n' "$argc") || { echo "skogai $*: stdout differs" && return 1; }
}

@test "env: text and JSON, with and without the environment set" {
    need_rust
    same env
    same --json env
    SKOGAI_LOCAL_DIR=elsewhere SKOGAI_COMMANDS=/a:/b:/a SKOGAI_LOG=/nope NO_COLOR=1 same env
    SKOGAI_JSON=true same env
    SKOGAI_JSON=false same env
    mkdir -p "$REPO/.skogai/config" && touch "$REPO/.skogai/config/mise.toml" && mkdir -p sub/.skogai
    cd sub && same env
}

@test "env: outside a git repo" {
    need_rust
    mkdir -p "$BATS_TEST_TMPDIR/plain/deep" && cd "$BATS_TEST_TMPDIR/plain/deep"
    same env
    mkdir .skogai && same env
}

@test "commands: discovery order, shadowing and reserved names" {
    need_rust
    export SKOGAI_COMMANDS="$BATS_TEST_TMPDIR/extra"
    make_module "$SKOGAI_COMMANDS" both
    make_module "$LOCAL/commands" both
    make_module "$LOCAL/commands" env
    make_module "$LOCAL/commands" zed
    touch "$LOCAL/commands/skogai-notexec"
    # The argc edition ships two modules as its last layer; the Rust one has no such layer.
    # These are argc modules without a usage spec, so only the argc edition can describe them.
    listed() { jq -S --arg shipped "$ARGC_ROOT/modules" '[.commands[] | select(.kind == "external" and (.path | startswith($shipped) | not)) | del(.spec, .effect, .description)]'; }
    diff <("$RUST" --json commands | listed) <(skogai --json commands | listed)
}

@test "commands: description and effect from a usage spec" {
    need_rust
    command -v usage >/dev/null || skip "needs usage"
    export SKOGAI_COMMANDS="$REPO_ROOT/examples/commands:$REPO_ROOT/.skogai/commands"
    listed() { grep -E '^(greet|hello|ping|demo) ' | tr -s ' '; }
    [[ $("$RUST" commands | listed | wc -l) == 4 ]]
    diff <("$RUST" commands | listed) <(skogai commands | listed)
}

@test "log runs: every filter" {
    need_rust
    write_log
    same log runs
    same log runs --status ok
    same log runs --status ok --status interrupted
    same log runs --status null
    same log runs --module hello
    same log runs --module hello --limit 1
    same log runs --limit 0
    same log runs --status nothing
    same log runs --log /does/not/exist
    same log runs --log "$REPO"
}

@test "log show: full id, prefix, ambiguous, unknown, and the exact bytes" {
    need_rust
    write_log
    same log show c0de0001-aaaa
    same log show d
    same log show c0de
    same log show nope
    same log show d --log /does/not/exist
}

@test "doctor: the groups both have, and --strict" {
    need_rust
    shared() { jq -S '[.checks[] | select(.category == "path" or .category == "tool")]'; }
    diff <("$RUST" --json doctor | shared) <(skogai --json doctor | shared)
    touch "$BATS_TEST_TMPDIR/file"
    export SKOGAI_STATE_DIR="$BATS_TEST_TMPDIR/file"
    diff <("$RUST" --json doctor | shared) <(skogai --json doctor | shared)
    run "$RUST" doctor --strict && [[ $status == 3 ]]
    run skogai doctor --strict && [[ $status == 3 ]]
    run skogai doctor && [[ $status == 0 ]]
}

@test "extensions: arguments, injected context and exit code" {
    need_rust
    export SKOGAI_COMMANDS="$REPO_ROOT/.skogai/commands"
    same demo a "b c" --exit 3 -- --x
    same demo --json --exit 130
}

@test "usage errors exit 2" {
    need_rust
    local -a line
    for line in "nope" "log show" "log runs --limit x" "env --nope" "--color=pink env" "doctor --strict=1"; do
        # shellcheck disable=SC2086
        same $line
    done
}

@test "--help goes to stdout, usage errors to stderr" {
    need_rust
    local cli
    for cli in skogai "$RUST"; do
        [[ $("$cli" --help 2>/dev/null) == *doctor* ]]
        [[ -z $("$cli" doctor --nope 2>/dev/null) ]]
    done
    [[ $(skogai module new --help 2>/dev/null) == *--command* ]]
}
