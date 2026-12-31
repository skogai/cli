#!/usr/bin/env bats
# Contract tests every SkogAI argc module is held to.
# Run by `skogai module test` with SKOGAI_TEST_MODULE and SKOGAI_TEST_HELPER set.

load "${SKOGAI_TEST_HELPER:?SKOGAI_TEST_HELPER must point to lib/test/helper.bash}"

@test "contract: module passes skogai module check --strict" {
    run skogai module check --strict "$SKOGAI_TEST_MODULE"
    assert_status 0
}

@test "contract: --help exits 0" {
    run skogai "$SKOGAI_TEST_MODULE" --help
    assert_status 0
}

@test "contract: unknown flag exits 2" {
    run skogai "$SKOGAI_TEST_MODULE" --skogai-nonexistent-flag-xyz
    assert_status 2
}

@test "contract: @meta effect is declared" {
    local path
    path="$(module_path)"
    run bash -c 'argc --argc-export "$1" | jq -e -L "$2" '\''include "effects"; worst_effect | . == "read" or . == "write" or . == "destructive"'\''' _ "$path" "$SKOGAI_LIB"
    assert_status 0
}

@test "contract: declared @env SKOGAI_<MOD>_* defaults resolve via skogai config" {
    local path prefix rows key expected
    path="$(module_path)"
    prefix="SKOGAI_${SKOGAI_TEST_MODULE^^}_"
    prefix="${prefix//-/_}"
    rows="$(argc --argc-export "$path" | jq -r --arg prefix "$prefix" '
        [.. | objects | .envs? // empty | .[] | select(.inherited | not)]
        | unique_by(.id)[]
        | select(.id | startswith($prefix))
        | select(.default.type == "Value")
        | [.id, .default.value] | @tsv')"
    while IFS=$'\t' read -r key expected; do
        [[ -n $key ]] || continue
        run skogai config get --show-origin "$key"
        assert_status 0
        assert_output_has "default	$expected"
    done <<<"$rows"
}

@test "contract: @meta check is valid when declared" {
    local path spec check_cmd first
    local -a words=()
    path="$(module_path)"
    spec="$(argc --argc-export "$path")"
    check_cmd="$(jq -r '.metadata.check // empty' <<<"$spec")"
    [[ -n $check_cmd ]] || skip "no @meta check declared"

    read -ra words <<<"$check_cmd"
    ((${#words[@]} > 0))
    first="${words[0]}"
    # @meta check is the command line without the module's own name.
    [[ $first != "$SKOGAI_TEST_MODULE" ]]

    # Verify argc accepts the declared check invocation without a usage error.
    local eval_out
    eval_out="$(argc --argc-eval "$path" "${words[@]}")"
    [[ $eval_out != "command cat >&2"*$'\nexit 1' ]]

    # Verify the target command (or default/root command) has read effect.
    run jq -e -L "$SKOGAI_LIB" --arg first "$first" '
        include "effects";
        with_effects |
        if (.subcommands | length) > 0 and ($first | startswith("-") | not) then
            ([.subcommands[] | select(.name == $first or ((.aliases // []) | index($first)))] | .[0]) as $sub
            | ($sub != null) and ($sub.metadata.effect == "read")
        elif .default_subcommand != null then
            .subcommands[.default_subcommand].metadata.effect == "read"
        else
            .metadata.effect == "read"
        end' <<<"$spec"
    assert_status 0
}
