#!/usr/bin/env bats
# Tests for modules/skogai-module

load helper

setup() {
    modules_setup
}

@test "skogai-module parses cleanly with argc and passes shellcheck" {
    run argc --argc-export "$MODULES_DIR/skogai-module"
    [[ $status -eq 0 ]]
    if command -v shellcheck >/dev/null 2>&1; then
        run shellcheck "$MODULES_DIR/skogai-module"
        [[ $status -eq 0 ]]
    fi
}

@test "module ls reports single-file, folder, and shadowed modules in text and JSON" {
    make_file_module "$LOCAL/commands" alpha
    make_folder_module "$LOCAL/commands" beta argc.sh
    make_file_module "$SKOGAI_CONFIG_DIR/commands" alpha "Lower alpha"

    run run_module ls --json
    [[ $status -eq 0 ]]
    jq -e 'any(.[]; .name == "alpha" and .layer == "local" and .shape == "file" and .kind == "argc" and .shadowed == false)' <<<"$output"
    jq -e 'any(.[]; .name == "beta" and .layer == "local" and .shape == "folder" and .kind == "argc" and .effect == "write")' <<<"$output"

    run run_module ls -a --json
    [[ $status -eq 0 ]]
    jq -e 'any(.[]; .name == "alpha" and .layer == "config" and .shadowed == true)' <<<"$output"
}

@test "module show, which, and env report full manifest and resolved settings" {
    make_folder_module "$LOCAL/commands" beta
    printf 'SKOGAI_BETA_LEVEL=debug\n' >"$LOCAL/skogai.env"

    run run_module which beta
    [[ $status -eq 0 && $output == "$LOCAL/commands/beta/skogai-beta" ]]

    run run_module show beta --json
    [[ $status -eq 0 ]]
    jq -e '.name == "beta" and .shape == "folder" and .version == "0.2.0" and .check == "ping"' <<<"$output"
    jq -e '.settings[0].key == "SKOGAI_BETA_LEVEL" and .settings[0].value == "debug" and .settings[0].source == "local"' <<<"$output"
    jq -e '.require_secrets[0].name == "BETA_TOKEN" and .require_secrets[0].present == false' <<<"$output"
    jq -e '.requires[0].name == "config" and .requires[0].present == true' <<<"$output"

    run run_module env beta
    [[ $status -eq 0 ]]
    [[ $output == *"export SKOGAI_MODULE=beta"* ]]
    [[ $output == *"export SKOGAI_MODULE_DIR=$LOCAL/commands/beta"* ]]
    [[ $output == *"export SKOGAI_BETA_LEVEL=debug"* ]]
}

@test "module new creates single-file and --folder modules that pass check --strict" {
    run run_module new greeter --command hello,read --effect write --describe "Says hello"
    [[ $status -eq 0 && $output == "$LOCAL/commands/skogai-greeter" ]]
    [[ -x $LOCAL/commands/skogai-greeter ]]
    grep -q 'source "${SKOGAI_LIB' "$LOCAL/commands/skogai-greeter"
    grep -q 'skogai_exec "$0" "$@"' "$LOCAL/commands/skogai-greeter"

    run run_module check greeter --strict
    [[ $status -eq 0 ]]

    run run_module new widget --folder --effect read --describe "Widget folder module"
    [[ $status -eq 0 && $output == "$LOCAL/commands/widget/skogai-widget" ]]
    [[ -x $LOCAL/commands/widget/skogai-widget ]]
    [[ -f $LOCAL/commands/widget/tests/widget.bats ]]

    run run_module check widget --strict
    [[ $status -eq 0 ]]

    run run_module new preview --dry-run
    [[ $status -eq 0 && ! -e $LOCAL/commands/skogai-preview ]]
}

@test "module check catches errors, missing requires, and respects --strict and --json" {
    cat >"$LOCAL/commands/skogai-bad" <<'MOD'
#!/usr/bin/env bash
# @meta require-tools surely-not-installed-xyz
# @meta requires nonexistent-mod
# @env SKOGAI_WRONG_KEY  Wrong prefix
# @option --port=80[`_ports`]  Default and choice fn
# @cmd
# @meta effect sideways
test() { :; }
_ports() { echo 80; }
eval "$(argc --argc-eval "$0" "$@")"
MOD
    chmod +x "$LOCAL/commands/skogai-bad"

    run run_module check bad
    [[ $status -eq 0 ]]
    [[ $output == *"no @describe"* ]]
    [[ $output == *"must start with SKOGAI_BAD_"* ]]
    [[ $output == *"cannot be combined"* ]]
    [[ $output == *"effect sideways"* ]]
    [[ $output == *"shadows a bash builtin"* ]]
    [[ $output == *"requires module nonexistent-mod, not found"* ]]
    [[ $output == *"surely-not-installed-xyz is not on PATH"* ]]

    run run_module check bad --strict
    [[ $status -eq 3 ]]

    run run_module check bad --json
    [[ $status -eq 0 ]]
    jq -e '.modules == ["bad"] and (.findings | length) >= 6' <<<"$output"
}

@test "shipped modules pass module check --strict" {
    run run_module check config module --strict
    [[ $status -eq 0 ]]
}

@test "module add writes when run, supports --dry-run, keeps edits, and module diff shows changes" {
    run run_module add config --dry-run
    [[ $status -eq 0 && $output == *"add   skogai-config"* && ! -e $LOCAL/commands/skogai-config ]]

    run run_module add config
    [[ $status -eq 0 && $output == *"add   skogai-config"* && -x $LOCAL/commands/skogai-config ]]

    run run_module add config
    [[ $status -eq 0 && $output == *"same  skogai-config"* ]]

    printf '\n# local tweak\n' >>"$LOCAL/commands/skogai-config"
    run run_module add config
    [[ $status -eq 0 && $output == *"keep  skogai-config"* ]]
    grep -q '# local tweak' "$LOCAL/commands/skogai-config"

    run run_module diff config
    [[ $status -eq 1 && $output == *"+# local tweak"* ]]
}

@test "module sandbox creates isolated layout, run wrapper, and protects non-sandbox dirs" {
    local sb="$BATS_TEST_TMPDIR/sb"
    run run_module sandbox "$sb" --shell bash
    [[ $status -eq 0 ]]
    [[ -f $sb/.sandbox && -x $sb/run && -d $sb/repo/.git && -d $sb/system/commands && -d $sb/config/commands ]]
    [[ $output == *"export SKOGAI_LOCAL_DIR="* && $output == *"cd "* ]]

    # Running again replaces the sandbox cleanly.
    run run_module sandbox "$sb" --shell fish
    [[ $status -eq 0 && $output == *"set -gx SKOGAI_LOCAL_DIR"* ]]

    # Non-sandbox directory is refused.
    local real_dir="$BATS_TEST_TMPDIR/real"
    mkdir -p "$real_dir"
    run run_module sandbox "$real_dir"
    [[ $status -eq 2 && $output == *"not a sandbox"* ]]
}

@test "module build and kdl produce standalone binary, manpage, and KDL spec" {
    make_file_module "$LOCAL/commands" alpha

    run run_module kdl alpha
    [[ $status -eq 0 && $output == *'cmd "alpha"'* ]]

    run run_module build alpha "$BATS_TEST_TMPDIR/dist"
    [[ $status -eq 0 && -x $BATS_TEST_TMPDIR/dist/bin/skogai-alpha ]]
    ! grep -q '^skogai_exec ' "$BATS_TEST_TMPDIR/dist/bin/skogai-alpha"
    ls "$BATS_TEST_TMPDIR"/dist/man/man1/*.1 >/dev/null
}

@test "module test runs framework contract, @meta requires contract, and own tests with --filter" {
    # Create a tiny dispatcher stub as SKOGAI_BIN so contract.bats can invoke skogai <mod>.
    local stub="$BATS_TEST_TMPDIR/skogai-stub"
    cat >"$stub" <<EOF
#!/usr/bin/env bash
set -euo pipefail
source "\${SKOGAI_LIB:?}/runtime.sh"
skogai_context
cmd="\$1"
shift
skogai_module_path "\$cmd" || { printf 'unknown: %s\n' "\$cmd" >&2; exit 2; }
SKOGAI_MODULE="\$cmd" SKOGAI_MODULE_DIR="\$REPLY_DIR" exec "\$REPLY" "\$@"
EOF
    chmod +x "$stub"

    # Required base module with its own contract.bats for dependents.
    make_folder_module "$LOCAL/commands" base
    cat >"$LOCAL/commands/base/tests/contract.bats" <<'EOF'
#!/usr/bin/env bats
@test "base contract: runs for dependent module" {
    [[ "$SKOGAI_TEST_MODULE" == "child" ]]
}
EOF

    # Dependent child module requiring base.
    mkdir -p "$LOCAL/commands/child/tests"
    cat >"$LOCAL/commands/child/skogai-child" <<'EOF'
#!/usr/bin/env bash
# @describe Child module depending on base
# @meta version 0.1.0
# @meta effect read
# @meta requires base
# @meta check ok
# @env SKOGAI_CHILD_GREETING=hi  Greeting text
# @cmd Print ok
# @meta effect read
ok() { printf '%s\n' "${SKOGAI_CHILD_GREETING:-hi}"; }
# shellcheck source=/dev/null
source "${SKOGAI_LIB:?run via skogai}/module.sh"
skogai_exec "$0" "$@"
EOF
    chmod +x "$LOCAL/commands/child/skogai-child"
    cat >"$LOCAL/commands/child/tests/child.bats" <<'EOF'
#!/usr/bin/env bats
@test "child own test: runs" {
    [[ "$SKOGAI_TEST_MODULE" == "child" ]]
}
EOF

    SKOGAI_BIN="$stub" run run_module test child
    [[ $status -eq 0 ]]
    [[ $output == *"base contract: runs for dependent module"* ]]
    [[ $output == *"child own test: runs"* ]]

    SKOGAI_BIN="$stub" run run_module test child --filter "child own test"
    [[ $status -eq 0 ]]
    [[ $output == *"child own test: runs"* ]]
    [[ $output != *"base contract:"* ]]
}
