#!/usr/bin/env bats
# One module, both engines: argc tags to usage KDL, and back.
load helper

setup_file() { command -v usage >/dev/null || skip "needs usage"; }

@test "the spec of the argc edition is valid usage, and renders" {
    skogai usage >"$BATS_TEST_TMPDIR/skogai.usage.kdl"
    run usage lint "$BATS_TEST_TMPDIR/skogai.usage.kdl" --warnings-as-errors
    [[ $status == 0 ]]
    usage generate markdown --file "$BATS_TEST_TMPDIR/skogai.usage.kdl" --out-file "$BATS_TEST_TMPDIR/skogai.md"
    grep -q -- '--strict' "$BATS_TEST_TMPDIR/skogai.md"
    usage generate json --file "$BATS_TEST_TMPDIR/skogai.usage.kdl" | jq -e '.cmd.subcommands.doctor.effect == "read"'
}

@test "every shipped module translates to one valid cmd" {
    local name
    for name in config module; do
        skogai module kdl "$name" >"$BATS_TEST_TMPDIR/$name.kdl"
        usage generate json --spec "bin x"$'\n'"$(<"$BATS_TEST_TMPDIR/$name.kdl")" | jq -e --arg n "$name" '.cmd.subcommands | keys == [$n]'
    done
}

@test "an argc module completes in the Rust skogai through its sidecar" {
    need_rust
    export SKOGAI_COMMANDS="$BATS_TEST_TMPDIR/shared"
    make_module "$SKOGAI_COMMANDS" mine
    skogai module kdl --write mine
    ln -s "$ARGC_ROOT/modules/skogai-module" "$SKOGAI_COMMANDS/"
    local bin="$BATS_TEST_TMPDIR/bin"
    mkdir "$bin" && ln -s "$RUST" "$bin/skogai"
    PATH="$bin:$PATH" "$RUST" usage >"$BATS_TEST_TMPDIR/rust.kdl"
    # usage -> mount -> Rust skogai -> sidecar -> skogai module complete -> argc
    PATH="$bin:$PATH" run usage complete-word --shell fish --file "$BATS_TEST_TMPDIR/rust.kdl" -- skogai mine ''
    [[ $output == $'ada\tFirst\nbob\tSecond' ]]
    PATH="$bin:$PATH" run "$RUST" mine bob
    [[ $output == *"bob mode=fast"* ]]
}

@test "a usage spec survives the trip to argc" {
    export SKOGAI_COMMANDS="$BATS_TEST_TMPDIR/foreign"
    mkdir "$SKOGAI_COMMANDS"
    printf '#!/bin/sh\necho "real $*"\n' >"$SKOGAI_COMMANDS/skogai-foreign"
    chmod +x "$SKOGAI_COMMANDS/skogai-foreign"
    cat >"$SKOGAI_COMMANDS/skogai-foreign.usage.kdl" <<'KDL'
cmd foreign help="Not an argc script" {
    flag "--size <size>" { choices { choice "s" help="Small"; choice "l" } }
    flag "--conf <file>" { complete type="path:toml" }
    cmd read help="Named like a builtin" {
        arg "<who>" { complete run="printf 'a\\:b:With a colon\\nc:Plain\\n'" descriptions=#true }
    }
    cmd secret hide=#true
}
KDL
    [[ $(complete foreign '') == $'read\nhelp' ]]
    [[ $(complete foreign read '') == $'a:b\nc' ]]
    [[ $(complete foreign --size '') == $'s\nl' ]]
    touch a.toml b.txt
    [[ $(complete foreign --conf '') == a.toml ]]
    # Running it never goes through argc's parser: the real program sees what was typed.
    [[ $(skogai foreign --whatever --help) == "real --whatever --help" ]]
}

@test "RESULTS.md says what the engines do today" {
    [[ "$(argc --argc-version) $(usage --version)" == "$(grep -oE 'argc [0-9.]+[0-9], usage [0-9.]+[0-9]' "$ARGC_ROOT/compare/RESULTS.md" | tr -d ,)" ]] ||
        skip "written with other versions of argc and usage"
    "$ARGC_ROOT/compare/run" --check
}
