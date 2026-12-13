#!/usr/bin/env bats
# The module concept: one argc script is the whole module.
load helper

@test "new scaffolds a module that runs, completes, is configurable and passes check" {
    run skogai module new greeter --command hello,read --effect write --describe "Says hello"
    [[ $output == "$LOCAL/commands/skogai-greeter" ]]
    [[ $(skogai greeter hello bob) == "hello bob" ]]
    # `read` is a builtin argc itself needs; the scaffold names the function read_().
    [[ $(skogai greeter read bob) == "read bob" ]]
    [[ $(complete greeter hello '') == world ]]
    skogai config set SKOGAI_GREETER_STYLE=loud
    [[ $(skogai greeter hello bob) == "HELLO BOB" ]]
    run skogai module check greeter --strict
    [[ $status == 0 && -z $output ]]
    run skogai module new greeter
    [[ $status == 2 && $output == *"already exists"* ]]
}

@test "new refuses names a module cannot have" {
    local name
    for name in env Upper 1st a_b; do
        run skogai module new "$name"
        [[ $status == 2 && ! -e $LOCAL/commands/skogai-$name ]]
    done
}

@test "a module's name further down a line never runs it" {
    printf '#!/usr/bin/env bash\n[[ $1 == --usage ]] || touch "$BATS_TEST_TMPDIR/ran"\n' >"$LOCAL/commands/skogai-trap"
    chmod +x "$LOCAL/commands/skogai-trap"
    export BATS_TEST_TMPDIR
    local line
    for line in "help trap" "env trap" "log trap" "log show trap" "commands trap" "--help trap"; do
        # shellcheck disable=SC2086
        run skogai $line
        [[ ! -e $BATS_TEST_TMPDIR/ran ]] || { echo "ran by: $line" && return 1; }
    done
    skogai trap && [[ -e $BATS_TEST_TMPDIR/ran ]]
}

@test "help explains modules, whatever they are written in" {
    export SKOGAI_COMMANDS="$REPO_ROOT/examples/commands"
    make_module "$LOCAL/commands" mine
    [[ $(skogai help) == "$(skogai --help | sed '/^External Commands:/,$d')"* ]]
    [[ $(skogai help log runs) == *--status* ]]
    [[ $(skogai help config set) == *"KEY=VALUE"* ]]
    [[ $(skogai help mine) == "The mine module"* ]]
    [[ $(skogai help hello) == *--loud* ]]
    [[ $(skogai help testonly 2>&1) == *"no such command"* ]]
    run skogai help log nope
    [[ $status == 2 && $output == *"no such command: log nope"* ]]
    [[ $(complete help log '') == $'runs\nshow' ]]
    [[ $(complete help conf) == config ]]
}

@test "commands says what each one may change" {
    export SKOGAI_COMMANDS="$REPO_ROOT/examples/commands"
    make_module "$LOCAL/commands" mine
    run skogai --json commands
    jq -e '[.commands[] | {(.name): .effect}] | add | .env == "read" and .mine == "read" and .config == "write" and .module == "write" and .log == "read"' <<<"$output"
    cat >"$LOCAL/commands/skogai-half" <<'MOD'
#!/usr/bin/env bash
# @describe One command says what it does, the other does not
# @cmd a
# @meta effect read
a() { :; }
# @cmd b
b() { :; }
eval "$(argc --argc-eval "$0" "$@")"
MOD
    chmod +x "$LOCAL/commands/skogai-half"
    skogai --json commands | jq -e '.commands[] | select(.name == "half") | has("effect") | not'
}

@test "the nearest layer wins and +layer reaches past it" {
    make_module "$LOCAL/commands" both here
    make_module "$SKOGAI_SYSTEM_DIR/commands" both system
    [[ $(skogai both) == "both from here:"* ]]
    [[ $(skogai +system both) == "both from system:"* ]]
    run skogai +nowhere both
    [[ $status == 2 && $output == *"no such layer"* ]]
}

@test "a module that changes on disk is picked up" {
    make_module "$LOCAL/commands" mine
    skogai --help | grep -q 'The mine module'
    printf '#!/usr/bin/env bash\necho raw "$@"\n' >"$LOCAL/commands/skogai-mine"
    touch -d '+2 seconds' "$LOCAL/commands/skogai-mine"
    [[ $(skogai mine --help) == "raw --help" ]]
}

@test "global flags reach a module as its own" {
    make_module "$LOCAL/commands" mine
    [[ $(skogai --json mine) == *json=1 ]]
    [[ $(skogai mine) == *json=0 ]]
    [[ $(skogai mine --json) == *json=1 ]]
}

@test "settings: environment, then local, config, system, then the tag's default" {
    make_module "$LOCAL/commands" mine
    [[ $(skogai config get SKOGAI_MINE_MODE --show-origin) == $'default\tfast' ]]
    skogai config set --layer system SKOGAI_MINE_MODE=slow
    [[ $(skogai config get SKOGAI_MINE_MODE --show-origin) == $'system\tslow' ]]
    skogai config set SKOGAI_MINE_MODE=fast
    [[ $(skogai config get SKOGAI_MINE_MODE --show-origin) == $'local\tfast' ]]
    [[ $(SKOGAI_MINE_MODE=slow skogai config get SKOGAI_MINE_MODE --show-origin) == $'env\tslow' ]]
    [[ $(skogai mine) == *mode=fast* ]]
    skogai config unset SKOGAI_MINE_MODE
    [[ $(skogai mine) == *mode=slow* ]]
}

@test "settings are validated when written and when used" {
    make_module "$LOCAL/commands" mine
    run skogai config set SKOGAI_MINE_MODE=sideways
    [[ $status == 2 && $output == *"fast, slow"* && ! -e $LOCAL/skogai.env ]]
    run skogai config set SKOGAI_MINE_TYPO=x
    [[ $status == 2 && $output == *"no module declares"* ]]
    SKOGAI_MINE_MODE=sideways run skogai mine
    [[ $status == 2 && $output == *SKOGAI_MINE_MODE* ]]
}

@test "config set keeps what it does not own" {
    make_module "$LOCAL/commands" mine
    printf '# a note\nSKOGAI_OTHER_KEY=1\nSKOGAI_MINE_MODE=slow\n' >"$LOCAL/skogai.env"
    skogai config set SKOGAI_MINE_MODE=fast
    [[ $(<"$LOCAL/skogai.env") == $'# a note\nSKOGAI_OTHER_KEY=1\nSKOGAI_MINE_MODE=fast' ]]
}

@test "a repo's config file cannot set anything but module settings" {
    make_module "$LOCAL/commands" mine
    printf 'PATH=/evil\nLD_PRELOAD=/evil.so\nSKOGAI_COMMANDS=/evil\nSKOGAI_CONFIG_DIR=/evil\nSKOGAI_MINE_MODE=slow\n' >"$LOCAL/skogai.env"
    cat >"$LOCAL/commands/skogai-dump" <<'MOD'
#!/usr/bin/env bash
# @describe dump
main() { env; }
eval "$(argc --argc-eval "$0" "$@")"
MOD
    chmod +x "$LOCAL/commands/skogai-dump"
    run skogai dump
    [[ $output == *SKOGAI_MINE_MODE=slow* && $output != *evil* ]]
}

@test "check finds what makes a module misbehave" {
    cat >"$LOCAL/commands/skogai-bad" <<'MOD'
#!/usr/bin/env bash
# @meta require-tools surely-not-installed
# @env SKOGAI_WRONG_KEY  Not under its own name
# @option --port=80[`_ports`]  A default and computed choices
# @cmd
# @meta effect sideways
test() { :; }
_ports() { echo 80; }
eval "$(argc --argc-eval "$0" "$@")"
MOD
    chmod +x "$LOCAL/commands/skogai-bad"
    run skogai module check bad
    [[ $status == 0 ]]
    [[ $output == *"no @describe"* && $output == *"must start with SKOGAI_BAD_"* && $output == *"cannot be combined"* ]]
    [[ $output == *"effect sideways"* && $output == *"shadows a bash builtin"* && $output == *"surely-not-installed is not on PATH"* ]]
    run skogai module check bad --strict
    [[ $status == 3 ]]
}

@test "the shipped modules pass their own check" {
    run skogai module check config module --strict
    [[ $status == 0 ]]
}

@test "usage errors exit 2, a module's own exit code passes through" {
    cat >"$LOCAL/commands/skogai-exits" <<'MOD'
#!/usr/bin/env bash
# @describe exits
# @arg code!
main() { exit "$argc_code"; }
eval "$(argc --argc-eval "$0" "$@")"
MOD
    chmod +x "$LOCAL/commands/skogai-exits"
    run skogai exits && [[ $status == 2 ]]
    run skogai exits 1 && [[ $status == 1 ]]
    run skogai exits 42 && [[ $status == 42 ]]
}

@test "build makes a module that runs without argc, and its man page" {
    make_module "$LOCAL/commands" mine
    run skogai module build mine "$BATS_TEST_TMPDIR/dist"
    [[ $(env PATH=/usr/bin:/bin "$BATS_TEST_TMPDIR/dist/bin/skogai-mine" bob) == *"bob mode=fast"* ]]
    ls "$BATS_TEST_TMPDIR"/dist/man/man1/*.1
}
