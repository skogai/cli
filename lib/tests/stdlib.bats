#!/usr/bin/env bats
# Unit tests for lib/module.sh, lib/runtime.sh, lib/effects.jq, and lib/argc-to-usage.jq.

setup() {
    bats_require_minimum_version 1.5.0
    REPO_ROOT="$(cd -P -- "${BATS_TEST_DIRNAME}/../.." && pwd)"
    export SKOGAI_LIB="$REPO_ROOT/lib"
    TEST_TMP="$BATS_TEST_TMPDIR"

    # Strip caller SKOGAI / SKOGAI_* vars so tests start clean.
    local v
    for v in $(compgen -e SKOGAI); do
        case "$v" in
        SKOGAI_LIB) ;;
        *) unset "$v" ;;
        esac
    done
    unset argc_json ARGC_COMPGEN
}

# --- lib/module.sh: skogai_is_json & skogai_die ------------------------------

@test "module.sh: skogai_is_json detects argc_json and SKOGAI_JSON" {
    # shellcheck source=../module.sh
    source "$SKOGAI_LIB/module.sh"

    ! skogai_is_json
    SKOGAI_JSON=0
    ! skogai_is_json
    SKOGAI_JSON=false
    ! skogai_is_json
    SKOGAI_JSON=1
    skogai_is_json
    SKOGAI_JSON=true
    skogai_is_json
    unset SKOGAI_JSON
    argc_json=1
    skogai_is_json
    argc_json=true
    skogai_is_json
}

@test "module.sh: skogai_die emits plain text error to stderr and exits with code" {
    run --separate-stderr bash -c 'source "$1/module.sh"; skogai_die 3 "policy rejected"' _ "$SKOGAI_LIB"
    [[ $status -eq 3 ]]
    [[ -z $output ]]
    [[ $stderr == "error: policy rejected" ]]
}

@test "module.sh: skogai_die emits valid compact JSON to stderr when SKOGAI_JSON=1" {
    run --separate-stderr env SKOGAI_JSON=1 bash -c 'source "$1/module.sh"; skogai_die 4 "bad \"quote\" \\ path"' _ "$SKOGAI_LIB"
    [[ $status -eq 4 ]]
    [[ -z $output ]]
    [[ $(jq -r '.error' <<<"$stderr") == 'bad "quote" \ path' ]]
    [[ $(jq -r '.code' <<<"$stderr") == "4" ]]
}

@test "module.sh: skogai_die emits JSON when argc_json=true" {
    run --separate-stderr bash -c 'source "$1/module.sh"; argc_json=true; skogai_die 2 "bad flag"' _ "$SKOGAI_LIB"
    [[ $status -eq 2 ]]
    [[ -z $output ]]
    [[ $stderr == '{"error":"bad flag","code":2}' ]]
}

# --- lib/module.sh: skogai_exec ----------------------------------------------

@test "module.sh: skogai_exec enforces exit 2 on rejected args and no-command help" {
    local mod="$TEST_TMP/skogai-demo"
    cat >"$mod" <<'EOF'
#!/usr/bin/env bash
# @describe Demo module
# @meta effect read
# @cmd Greet someone
# @arg name!
greet() { printf 'hello %s\n' "$argc_name"; }
# @cmd Tool check
# @meta require-tools definitely_not_a_real_tool_xyz
missing_tool() { echo never; }
source "${SKOGAI_LIB:?}/module.sh"
skogai_exec "$0" "$@"
EOF
    chmod +x "$mod"

    # Valid invocation -> exit 0
    run --separate-stderr "$mod" greet world
    [[ $status -eq 0 ]]
    [[ $output == "hello world" ]]

    # --help -> exit 0
    run "$mod" --help
    [[ $status -eq 0 ]]

    # Unknown flag -> exit 2 (not argc's default 1)
    run "$mod" --no-such-flag
    [[ $status -eq 2 ]]

    # Unknown subcommand -> exit 2
    run "$mod" nope
    [[ $status -eq 2 ]]

    # Missing required arg -> exit 2
    run "$mod" greet
    [[ $status -eq 2 ]]

    # No command on subcommand-only script -> help on stderr + exit 2
    run --separate-stderr "$mod"
    [[ $status -eq 2 ]]
    [[ -z $output ]]
    [[ $stderr == *"Usage:"* ]]

    # Missing require-tools stays exit 1 (runtime error, not usage error)
    run "$mod" missing_tool
    [[ $status -eq 1 ]]
}

@test "module.sh: skogai_exec allows no args for scripts with main() or default-subcommand" {
    local mod_main="$TEST_TMP/skogai-main"
    cat >"$mod_main" <<'EOF'
#!/usr/bin/env bash
# @describe Main script
# @meta effect read
main() { echo "ran-main"; }
source "${SKOGAI_LIB:?}/module.sh"
skogai_exec "$0" "$@"
EOF
    chmod +x "$mod_main"

    run "$mod_main"
    [[ $status -eq 0 ]]
    [[ $output == "ran-main" ]]

    local mod_def="$TEST_TMP/skogai-def"
    cat >"$mod_def" <<'EOF'
#!/usr/bin/env bash
# @describe Default subcommand script
# @cmd Default command
# @meta default-subcommand
# @meta effect read
ls_() { echo "ran-default"; }
source "${SKOGAI_LIB:?}/module.sh"
skogai_exec "$0" "$@"
EOF
    chmod +x "$mod_def"

    run "$mod_def"
    [[ $status -eq 0 ]]
    [[ $output == "ran-default" ]]
}

# --- lib/module.sh: skogai_data_dir ------------------------------------------

@test "module.sh: skogai_data_dir uses SKOGAI_MODULE_DIR or resolves script dir" {
    local real_dir="$TEST_TMP/real-mod"
    mkdir -p "$real_dir"
    cat >"$real_dir/skogai-loc" <<'EOF'
#!/usr/bin/env bash
source "${SKOGAI_LIB:?}/module.sh"
skogai_data_dir
EOF
    chmod +x "$real_dir/skogai-loc"
    ln -s "$real_dir/skogai-loc" "$TEST_TMP/link-loc"

    # Without SKOGAI_MODULE_DIR: resolves through symlink to script dir
    run "$TEST_TMP/link-loc"
    [[ $status -eq 0 ]]
    [[ $output == "$real_dir" ]]

    # With SKOGAI_MODULE_DIR: returns it verbatim
    run env SKOGAI_MODULE_DIR="$TEST_TMP/custom-data" "$TEST_TMP/link-loc"
    [[ $status -eq 0 ]]
    [[ $output == "$TEST_TMP/custom-data" ]]
}

# --- lib/module.sh: skogai_atomic_write --------------------------------------

@test "module.sh: skogai_atomic_write creates file with 0644 and preserves existing mode" {
    # shellcheck source=../module.sh
    source "$SKOGAI_LIB/module.sh"

    local target="$TEST_TMP/nested/out.txt"
    printf 'hello\n' | skogai_atomic_write "$target"
    [[ -f $target ]]
    [[ $(<"$target") == "hello" ]]
    [[ $(stat -c '%a' "$target") == "644" ]]

    chmod 750 "$target"
    printf 'updated\n' | skogai_atomic_write "$target"
    [[ $(<"$target") == "updated" ]]
    [[ $(stat -c '%a' "$target") == "750" ]]
}

@test "module.sh: skogai_atomic_write exits 4 on IO failure with no stray temp files" {
    local ro_dir="$TEST_TMP/readonly"
    mkdir -p "$ro_dir"
    chmod 555 "$ro_dir"

    run --separate-stderr env SKOGAI_JSON=1 bash -c 'source "$1/module.sh"; printf x | skogai_atomic_write "$2/file.txt"' _ "$SKOGAI_LIB" "$ro_dir"
    chmod 755 "$ro_dir"
    [[ $status -eq 4 ]]
    [[ $(jq -r '.code' <<<"$stderr") == "4" ]]
    [[ -z $(ls -A "$ro_dir") ]]
}

# --- lib/module.sh: validators & secrets -------------------------------------

@test "module.sh: skogai_valid_int validates bounds and emits TAB suggestions" {
    # shellcheck source=../module.sh
    source "$SKOGAI_LIB/module.sh"

    run skogai_valid_int 50 0 100 10 50 100
    [[ $status -eq 0 && $output == "50" ]]

    run skogai_valid_int -5 -10 10
    [[ $status -eq 0 && $output == "-5" ]]

    run skogai_valid_int 101 0 100
    [[ $status -eq 1 && $output == "an integer from 0 to 100" ]]

    run skogai_valid_int abc 0 ""
    [[ $status -eq 1 && $output == "an integer, 0 or more" ]]

    run env ARGC_COMPGEN=1 bash -c 'source "$1/module.sh"; skogai_valid_int "" 0 100 10 50 100' _ "$SKOGAI_LIB"
    [[ $status -eq 0 ]]
    [[ $output == $'10\n50\n100' ]]
}

@test "module.sh: skogai_valid_name validates kebab-case identifiers" {
    # shellcheck source=../module.sh
    source "$SKOGAI_LIB/module.sh"

    for good in a hello foo-bar-2; do
        run skogai_valid_name "$good"
        [[ $status -eq 0 && $output == "$good" ]]
    done

    for bad in "" Foo 1abc -abc foo_bar foo.bar; do
        run skogai_valid_name "$bad"
        [[ $status -eq 1 && $output == *'^[a-z][a-z0-9-]*$'* ]]
    done
}

@test "module.sh: skogai_require_secrets checks env vars and hints mise x --secrets" {
    run bash -c 'source "$1/module.sh"; export A=secret_a B=secret_b; skogai_require_secrets A B' _ "$SKOGAI_LIB"
    [[ $status -eq 0 ]]

    run --separate-stderr env SKOGAI_MODULE=deploy PRESENT=super_secret_val bash -c 'source "$1/module.sh"; skogai_require_secrets PRESENT MISSING_ONE MISSING_TWO' _ "$SKOGAI_LIB"
    [[ $status -eq 1 ]]
    [[ $stderr == *"MISSING_ONE"* ]]
    [[ $stderr == *"MISSING_TWO"* ]]
    [[ $stderr == *"mise x --secrets MISSING_ONE,MISSING_TWO -- skogai deploy"* ]]
    [[ $stderr != *"super_secret_val"* ]]
}

# --- lib/runtime.sh: context & layers ----------------------------------------

@test "runtime.sh: skogai_context matches src/context.rs resolution rules" {
    local hub="$TEST_TMP/hub"
    local repo="$hub/.skogai/src/subrepo"
    local nested="$repo/a/b"
    local home="$TEST_TMP/home"
    mkdir -p "$hub/.skogai/config" "$repo/.git" "$nested" "$home"
    : >"$hub/.skogai/config/mise.toml"
    mkdir -p "$repo/.skogai"

    run bash -c '
        cd "$1"
        export HOME="$2"
        unset XDG_CONFIG_HOME XDG_STATE_HOME
        source "$3/runtime.sh"
        skogai_context
        printf "%s\n%s\n%s\n%s\n%s\n%s\n" "$SKOGAI" "$SKOGAI_LOCAL_DIR" "$SKOGAI_CONFIG_DIR" "$SKOGAI_STATE_DIR" "$SKOGAI_SYSTEM_DIR" "$SKOGAI_GIT_ROOT"
    ' _ "$nested" "$home" "$SKOGAI_LIB"
    [[ $status -eq 0 ]]
    [[ ${lines[0]} == "$hub" ]]
    [[ ${lines[1]} == "$repo/.skogai" ]]
    [[ ${lines[2]} == "$home/.config/skogai" ]]
    [[ ${lines[3]} == "$home/.local/state/skogai" ]]
    [[ ${lines[4]} == "/etc/skogai" ]]
    [[ ${lines[5]} == "$repo" ]]
}

@test "runtime.sh: skogai_layers emits layers in precedence order including shipped" {
    run bash -c '
        export SKOGAI_COMMANDS="$1/e1:$1/e2"
        export SKOGAI_LOCAL_DIR="$1/local"
        export SKOGAI_CONFIG_DIR="$1/config"
        export SKOGAI_SYSTEM_DIR="$1/system"
        export PATH="$1/bin:/usr/bin"
        source "$2/runtime.sh"
        skogai_layers
    ' _ "$TEST_TMP" "$SKOGAI_LIB"
    [[ $status -eq 0 ]]
    [[ ${lines[0]} == $'env\t'"$TEST_TMP/e1" ]]
    [[ ${lines[1]} == $'env\t'"$TEST_TMP/e2" ]]
    [[ ${lines[2]} == $'local\t'"$TEST_TMP/local/commands" ]]
    [[ ${lines[3]} == $'config\t'"$TEST_TMP/config/commands" ]]
    [[ ${lines[4]} == $'system\t'"$TEST_TMP/system/commands" ]]
    [[ ${lines[5]} == $'path\t'"$TEST_TMP/bin" ]]
    [[ ${lines[${#lines[@]}-1]} == $'shipped\t'"$REPO_ROOT/modules" ]]
}

# --- lib/runtime.sh: module discovery ----------------------------------------

@test "runtime.sh: skogai_modules discovers single-file and folder modules with shadowing" {
    local root="$TEST_TMP/disc"
    local local_cmd="$root/local/commands"
    local cfg_cmd="$root/config/commands"
    local path_bin="$root/bin"
    local fake_lib="$root/pkg/lib"
    local shipped="$root/pkg/modules"

    mkdir -p "$local_cmd/alpha" "$local_cmd/fold1" "$local_cmd/fold2" "$local_cmd/both" \
        "$cfg_cmd" "$path_bin/pathfold" "$fake_lib" "$shipped"
    cp "$SKOGAI_LIB/runtime.sh" "$fake_lib/runtime.sh"

    mk_exec() {
        printf '#!/usr/bin/env bash\necho ok\n' >"$1"
        chmod +x "$1"
    }

    # Single-file with sibling data dir -> dir is <commands>/alpha
    mk_exec "$local_cmd/skogai-alpha"
    # Single-file without sibling data dir -> dir is <commands>
    mk_exec "$local_cmd/skogai-beta"
    # Folder module with skogai-<name>
    mk_exec "$local_cmd/fold1/skogai-fold1"
    # Folder module with argc.sh
    mk_exec "$local_cmd/fold2/argc.sh"
    # Folder module with BOTH skogai-<name> and argc.sh -> prefers skogai-<name>
    mk_exec "$local_cmd/both/skogai-both"
    mk_exec "$local_cmd/both/argc.sh"
    # Reserved core builtin -> shadowed by builtin
    mk_exec "$local_cmd/skogai-env"
    # Non-executable -> ignored
    printf '#!/usr/bin/env bash\n' >"$local_cmd/skogai-noexec"
    # Lower layer shadowed by local
    mk_exec "$cfg_cmd/skogai-alpha"
    # PATH single-file discovered, PATH folder ignored
    mk_exec "$path_bin/skogai-frompath"
    mk_exec "$path_bin/pathfold/argc.sh"
    # Shipped framework modules (config, module) are NOT blocked as builtin
    mk_exec "$shipped/skogai-config"
    mk_exec "$shipped/skogai-module"

    run bash -c '
        export SKOGAI_LIB="$1"
        export SKOGAI_LOCAL_DIR="$2/local"
        export SKOGAI_CONFIG_DIR="$2/config"
        export SKOGAI_SYSTEM_DIR="$2/system"
        export PATH="$2/bin"
        source "$SKOGAI_LIB/runtime.sh"
        skogai_modules
    ' _ "$fake_lib" "$root"
    [[ $status -eq 0 ]]

    # Verify rows
    grep -Fx $'alpha\tlocal\t'"$local_cmd/skogai-alpha"$'\t'"$local_cmd/alpha"$'\t' <<<"$output"
    grep -Fx $'beta\tlocal\t'"$local_cmd/skogai-beta"$'\t'"$local_cmd"$'\t' <<<"$output"
    grep -Fx $'fold1\tlocal\t'"$local_cmd/fold1/skogai-fold1"$'\t'"$local_cmd/fold1"$'\t' <<<"$output"
    grep -Fx $'fold2\tlocal\t'"$local_cmd/fold2/argc.sh"$'\t'"$local_cmd/fold2"$'\t' <<<"$output"
    grep -Fx $'both\tlocal\t'"$local_cmd/both/skogai-both"$'\t'"$local_cmd/both"$'\t' <<<"$output"
    grep -Fx $'env\tlocal\t'"$local_cmd/skogai-env"$'\t'"$local_cmd"$'\tbuiltin' <<<"$output"
    grep -Fx $'alpha\tconfig\t'"$cfg_cmd/skogai-alpha"$'\t'"$cfg_cmd"$'\t'"$local_cmd/skogai-alpha" <<<"$output"
    grep -Fx $'frompath\tpath\t'"$path_bin/skogai-frompath"$'\t'"$path_bin"$'\t' <<<"$output"
    grep -Fx $'config\tshipped\t'"$shipped/skogai-config"$'\t'"$shipped"$'\t' <<<"$output"
    grep -Fx $'module\tshipped\t'"$shipped/skogai-module"$'\t'"$shipped"$'\t' <<<"$output"

    ! grep -q 'noexec' <<<"$output"
    ! grep -q 'pathfold' <<<"$output"

    # skogai_module_path sets REPLY, REPLY_DIR, REPLY_LAYER (and respects optional layer filter)
    run bash -c '
        export SKOGAI_LIB="$1"
        export SKOGAI_LOCAL_DIR="$2/local"
        export SKOGAI_CONFIG_DIR="$2/config"
        export SKOGAI_SYSTEM_DIR="$2/system"
        export PATH="$2/bin"
        source "$SKOGAI_LIB/runtime.sh"
        skogai_module_path fold2
        printf "%s|%s|%s\n" "$REPLY" "$REPLY_DIR" "$REPLY_LAYER"
        skogai_module_path alpha config
        printf "%s|%s|%s\n" "$REPLY" "$REPLY_DIR" "$REPLY_LAYER"
    ' _ "$fake_lib" "$root"
    [[ $status -eq 0 ]]
    [[ ${lines[0]} == "$local_cmd/fold2/argc.sh|$local_cmd/fold2|local" ]]
    [[ ${lines[1]} == "$cfg_cmd/skogai-alpha|$cfg_cmd|config" ]]
}

@test "runtime.sh: skogai_is_argc detects --argc-eval and skogai_exec only" {
    # shellcheck source=../runtime.sh
    source "$SKOGAI_LIB/runtime.sh"

    printf '#!/usr/bin/env bash\neval "$(argc --argc-eval "$0" "$@")"\n' >"$TEST_TMP/a.sh"
    printf '#!/usr/bin/env bash\nsource "$SKOGAI_LIB/module.sh"\nskogai_exec "$0" "$@"\n' >"$TEST_TMP/b.sh"
    printf '#!/usr/bin/env bash\necho plain\n' >"$TEST_TMP/c.sh"
    printf '\x00\x01\x02--argc-eval\x00' >"$TEST_TMP/bin"

    skogai_is_argc "$TEST_TMP/a.sh"
    skogai_is_argc "$TEST_TMP/b.sh"
    ! skogai_is_argc "$TEST_TMP/c.sh"
    ! skogai_is_argc "$TEST_TMP/bin"
}

# --- lib/runtime.sh: config allowlist & reading ------------------------------

@test "runtime.sh: skogai_config_key enforces strict allowlist and blocks core/reserved vars" {
    # shellcheck source=../runtime.sh
    source "$SKOGAI_LIB/runtime.sh"

    # Allowed module settings
    for ok in SKOGAI_NOTES_DIR SKOGAI_FOO_BAR_2 SKOGAI_MOD1_OPT; do
        skogai_config_key "$ok"
    done

    # Blocked non-SKOGAI, single-segment, and core/reserved vars
    for blocked in \
        PATH LD_PRELOAD HOME IFS \
        SKOGAI SKOGAI_COMMANDS SKOGAI_LOG SKOGAI_JSON SKOGAI_QUIET \
        SKOGAI_VERBOSE SKOGAI_COLOR SKOGAI_AGENT SKOGAI_LIB SKOGAI_MODULE \
        SKOGAI_MODULE_DIR SKOGAI_LOCAL_DIR SKOGAI_CONFIG_DIR \
        SKOGAI_STATE_DIR SKOGAI_SYSTEM_DIR SKOGAI_ARGC_ROOT SKOGAI_ARGC_FOO \
        SKOGAI_lowercase_key "SKOGAI_BAD-KEY"; do
        ! skogai_config_key "$blocked"
    done
}

@test "runtime.sh: skogai_config_file and skogai_config_read filter disallowed keys" {
    # shellcheck source=../runtime.sh
    source "$SKOGAI_LIB/runtime.sh"

    export SKOGAI_LOCAL_DIR="$TEST_TMP/local"
    export SKOGAI_CONFIG_DIR="$TEST_TMP/config"
    export SKOGAI_SYSTEM_DIR="$TEST_TMP/system"

    skogai_config_file local && [[ $REPLY == "$TEST_TMP/local/skogai.env" ]]
    skogai_config_file config && [[ $REPLY == "$TEST_TMP/config/skogai.env" ]]
    skogai_config_file system && [[ $REPLY == "$TEST_TMP/system/skogai.env" ]]
    ! skogai_config_file bogus

    cat >"$TEST_TMP/sample.env" <<'EOF'
# comment line

PATH=/evil/bin
SKOGAI_COMMANDS=/evil/cmds
SKOGAI_LOCAL_DIR=/evil/local
SKOGAI_MODULE_DIR=/evil/mod
SKOGAI_NOTES_DIR=/good/notes
SKOGAI_FOO_URL=https://example.com/?a=1&b=2
EOF

    run skogai_config_read "$TEST_TMP/sample.env"
    [[ $status -eq 0 ]]
    [[ ${#lines[@]} -eq 2 ]]
    [[ ${lines[0]} == "SKOGAI_NOTES_DIR=/good/notes" ]]
    [[ ${lines[1]} == "SKOGAI_FOO_URL=https://example.com/?a=1&b=2" ]]
}

# --- lib/effects.jq & lib/argc-to-usage.jq -----------------------------------

@test "lib/effects.jq and lib/argc-to-usage.jq translate argc export to KDL" {
    local mod="$TEST_TMP/skogai-sample"
    cat >"$mod" <<'EOF'
#!/usr/bin/env bash
# @describe Sample module
# @meta version 1.0.0
# @cmd Read something
# @meta effect read
# @arg id!  Identifier
get() { :; }
source "${SKOGAI_LIB:?}/module.sh"
skogai_exec "$0" "$@"
EOF

    run bash -c 'argc --argc-export "$1" | jq -r -L "$2" '\''include "effects"; worst_effect'\''' _ "$mod" "$SKOGAI_LIB"
    [[ $status -eq 0 && $output == "read" ]]

    run bash -c 'argc --argc-export "$1" | jq -r -L "$2" --arg name sample -f "$2/argc-to-usage.jq"' _ "$mod" "$SKOGAI_LIB"
    [[ $status -eq 0 ]]
    [[ $output == *'cmd "sample" help="Sample module" effect=read subcommand_required=#true'* ]]
    [[ $output == *'cmd "get" help="Read something" effect=read'* ]]
}

# --- lib/runtime.sh: skogai_load_config & relative local dir -----------------

@test "runtime.sh: skogai_load_config respects precedence and blocks disallowed keys" {
    mkdir -p "$TEST_TMP/sys" "$TEST_TMP/cfg" "$TEST_TMP/loc"
    cat >"$TEST_TMP/sys/skogai.env" <<'EOF'
SKOGAI_DEMO_A=from_sys
SKOGAI_DEMO_B=from_sys
SKOGAI_DEMO_C=from_sys
SKOGAI_COMMANDS=/evil/sys
EOF
    cat >"$TEST_TMP/cfg/skogai.env" <<'EOF'
SKOGAI_DEMO_B=from_cfg
SKOGAI_DEMO_C=from_cfg
EOF
    cat >"$TEST_TMP/loc/skogai.env" <<'EOF'
SKOGAI_DEMO_C=from_loc
PATH=/evil/path
EOF

    run bash -c '
        export SKOGAI_SYSTEM_DIR="$1/sys"
        export SKOGAI_CONFIG_DIR="$1/cfg"
        export SKOGAI_LOCAL_DIR="$1/loc"
        export SKOGAI_DEMO_ENV=from_caller
        export SKOGAI_DEMO_A=caller_wins
        orig_path="$PATH"
        source "$2/runtime.sh"
        skogai_load_config
        printf "%s|%s|%s|%s|%s|%s\n" \
            "$SKOGAI_DEMO_A" "$SKOGAI_DEMO_B" "$SKOGAI_DEMO_C" "$SKOGAI_DEMO_ENV" \
            "${SKOGAI_COMMANDS:-unset}" "$([[ $PATH == "$orig_path" ]] && echo safe || echo clobbered)"
    ' _ "$TEST_TMP" "$SKOGAI_LIB"
    [[ $status -eq 0 ]]
    [[ $output == "caller_wins|from_cfg|from_loc|from_caller|unset|safe" ]]
}

@test "runtime.sh: skogai_context resolves relative SKOGAI_LOCAL_DIR against git root" {
    local repo="$TEST_TMP/relrepo"
    mkdir -p "$repo/.git" "$repo/nested"
    run bash -c '
        cd "$1/nested"
        export SKOGAI_LOCAL_DIR=".custom-skogai"
        source "$2/runtime.sh"
        skogai_context
        printf "%s\n" "$SKOGAI_LOCAL_DIR"
    ' _ "$repo" "$SKOGAI_LIB"
    [[ $status -eq 0 ]]
    [[ $output == "$repo/.custom-skogai" ]]
}

# --- lib/test/helper.bash ----------------------------------------------------

@test "test/helper.bash: skogai_setup isolates git repo and strips caller SKOGAI env" {
    run bash -c '
        export BATS_TEST_TMPDIR="$1/iso"
        export SKOGAI="/should/be/stripped"
        export SKOGAI_DEMO_LEAK="nope"
        export SKOGAI_TEST_COMMANDS="$1/extra-cmds"
        source "$2/test/helper.bash"
        skogai_setup
        [[ -d "$REPO/.git" ]]
        [[ "$PWD" == "$REPO" ]]
        [[ -z "${SKOGAI:-}" ]]
        [[ -z "${SKOGAI_DEMO_LEAK:-}" ]]
        [[ "$SKOGAI_COMMANDS" == "$1/extra-cmds" ]]
        [[ "$SKOGAI_SYSTEM_DIR" == "$BATS_TEST_TMPDIR/system" ]]
        [[ "$SKOGAI_CONFIG_DIR" == "$BATS_TEST_TMPDIR/config" ]]
        [[ "$SKOGAI_STATE_DIR" == "$BATS_TEST_TMPDIR/state" ]]
        status=0 output="hello world"
        assert_status 0
        assert_output_has "hello"
        refute_output_has "goodbye"
        assert_dir "$REPO"
        refute_file "$REPO/missing"
    ' _ "$TEST_TMP" "$SKOGAI_LIB"
    [[ $status -eq 0 ]]
}

@test "strict mode: module.sh and runtime.sh work cleanly under set -euo pipefail" {
    local root="$TEST_TMP/strict"
    mkdir -p "$root/local/commands/fold" "$root/config" "$root/system"
    printf '#!/usr/bin/env bash\necho a\n' >"$root/local/commands/skogai-one"
    printf '#!/usr/bin/env bash\necho b\n' >"$root/local/commands/skogai-two"
    printf '#!/usr/bin/env bash\necho c\n' >"$root/local/commands/fold/argc.sh"
    chmod +x "$root/local/commands/skogai-one" "$root/local/commands/skogai-two" "$root/local/commands/fold/argc.sh"
    printf '# comment\nPATH=/bad\nSKOGAI_ONE_OPT=yes\n' >"$root/local/skogai.env"

    run bash -c '
        set -euo pipefail
        export SKOGAI_LOCAL_DIR="$1/local"
        export SKOGAI_CONFIG_DIR="$1/config"
        export SKOGAI_SYSTEM_DIR="$1/system"
        source "$2/module.sh"
        source "$2/runtime.sh"
        skogai_context
        skogai_load_config
        mods="$(skogai_modules local)"
        [[ $(wc -l <<<"$mods") -eq 3 ]]
        skogai_module_path fold local
        [[ $REPLY == "$1/local/commands/fold/argc.sh" ]]
        [[ $SKOGAI_ONE_OPT == "yes" ]]
        printf "ok\n" | skogai_atomic_write "$1/written.txt"
        [[ $(<"$1/written.txt") == "ok" ]]
    ' _ "$root" "$SKOGAI_LIB"
    [[ $status -eq 0 ]]
}
