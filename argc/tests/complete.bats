#!/usr/bin/env bats
# What TAB offers, asked the way a shell asks: through the launcher.
load helper

@test "commands come from the core and from every layer" {
    make_module "$LOCAL/commands" mine
    run complete ''
    [[ $'\n'$output$'\n' == *$'\n'doctor$'\n'* && $'\n'$output$'\n' == *$'\n'mine$'\n'* && $'\n'$output$'\n' == *$'\n'config$'\n'* ]]
}

@test "module names stay out of the core's own commands" {
    make_module "$LOCAL/commands" mine
    run complete env ''
    [[ $output == *SKOGAI_LOCAL_DIR* && $output != *mine* ]]
}

@test "a module completes with its own choice function, context included" {
    make_module "$LOCAL/commands" mine
    [[ $(complete mine '') == $'ada\nbob' ]]
    [[ $(complete --json mine b) == bob ]]
    # The same module follows the directory, not an install step.
    cd "$BATS_TEST_TMPDIR"
    [[ $(complete mine '') != *ada* ]]
}

@test "+layer narrows what is offered" {
    make_module "$LOCAL/commands" mine
    [[ $(complete +l) == +local ]]
    run complete +shipped ''
    [[ $output == *config* && $output != *mine* ]]
}

@test "the part of the word argc already consumed survives the hand-over" {
    [[ $(complete --color=a) == $'--color=auto\n--color=always' ]]
    [[ $(complete doctor --category path,t) == path,tool ]]
    [[ $(complete doctor --category=path,tool,c) == $'--category=path,tool,completion\n--category=path,tool,commands' ]]
    [[ $(complete doctor --category path,) != *path,path* ]]
    touch "$REPO/x.jsonl" "$REPO/y.txt"
    [[ $(complete log show --log=) == --log=x.jsonl ]]
}

@test "runs, outcomes and modules come from the log on the line" {
    write_log
    [[ $(complete log show '') == $'d00d0003-cccc\nc0de0002-bbbb\nc0de0001-aaaa' ]]
    [[ $(complete log show d) == d00d0003-cccc ]]
    run complete log runs --status ''
    [[ $output == *ok* && $output == *rejected* && $output == *interrupted* ]]
    run complete log runs --module ''
    [[ ${lines[0]} == hello && ${lines[1]} == other ]]
    [[ -z $(complete log show --log /does/not/exist '') ]]
}

@test "config set: keys without a space after =, then that key's values" {
    make_module "$LOCAL/commands" mine
    run argc --argc-compgen bash "$ARGC_ROOT/bin/skogai" skogai config set SKOGAI_M
    [[ $output == SKOGAI_MINE_MODE= ]]
    [[ $(complete config set SKOGAI_MINE_MODE=) == $'SKOGAI_MINE_MODE=fast\nSKOGAI_MINE_MODE=slow' ]]
    [[ $(complete config set SKOGAI_MINE_MODE=s) == SKOGAI_MINE_MODE=slow ]]
}

@test "config unset offers only what the layer has" {
    make_module "$LOCAL/commands" mine
    skogai config set --layer config SKOGAI_MINE_MODE=slow
    [[ $(complete config unset --layer config '') == SKOGAI_MINE_MODE ]]
    [[ $(complete config unset '') != *SKOGAI_MINE_MODE* ]]
}

@test "nothing a hook prints becomes a candidate" {
    [[ $(complete -v log runs --limit '') == $'1\n10\n50\n100' ]]
}

@test "extensions written for usage complete here too" {
    command -v usage >/dev/null || skip "needs usage"
    export SKOGAI_COMMANDS="$REPO_ROOT/examples/commands"
    [[ $(complete hello '') == $'world\nskogix\nagent' ]]
    [[ $(complete hello --l) == --loud ]]
    [[ $(complete ping --c) == --count ]]
}

@test "a real zsh and a real bash insert the candidate" {
    write_log
    local bin="$BATS_TEST_TMPDIR/bin"
    mkdir "$bin" && ln -s "$ARGC_ROOT/bin/skogai" "$bin/skogai"
    # Found by name on PATH, the way argc's own integration looks a command up.
    PATH="$bin:$PATH" run argc --argc-compgen zsh - skogai log show c0de0001
    [[ $output == c0de0001-aaaa* ]]
    PATH="$bin:$PATH" run bash --norc -c '
        compopt() { :; }
        source <(argc --argc-completions bash skogai) 2>/dev/null
        COMP_LINE="skogai log show c0de0001" COMP_POINT=24 COMPREPLY=()
        _argc_completer; printf "%s" "${COMPREPLY[@]}"'
    [[ $output == c0de0001-aaaa* ]]
}
