# shellcheck shell=bash
# Base bats test helper for SkogAI modules: `load "$SKOGAI_TEST_HELPER"`.
# Each test runs in an isolated empty git repo inside $BATS_TEST_TMPDIR with its own
# system/, config/, state/, and repo/.skogai/ layers and all caller SKOGAI_* env stripped.
#
# Env set by `skogai module test` (all optional when running standalone):
#   SKOGAI_BIN              path to skogai binary (default: skogai on PATH)
#   SKOGAI_LIB              path to lib/ directory (default: parent of this file)
#   SKOGAI_TEST_MODULE      name of the module under test
#   SKOGAI_TEST_HELPER      path to this file
#   SKOGAI_TEST_COMMANDS    extra SKOGAI_COMMANDS dirs to keep visible in isolation
#   SKOGAI_TEST_MODULE_PATH explicit path to the module executable under test
#   SKOGAI_TEST_MODULE_DIR  explicit path to the module directory under test

# shellcheck disable=SC2034,SC2154 # BATS_TEST_TMPDIR, status, output are provided by bats; REPO/LOCAL are exported to tests
skogai_setup() {
    local v
    # run --separate-stderr requires bats >= 1.5.0
    if declare -F bats_require_minimum_version >/dev/null 2>&1; then
        bats_require_minimum_version 1.5.0
    fi

    # Strip caller SKOGAI / SKOGAI_* env so user config never shadows test layers.
    for v in $(compgen -e SKOGAI); do
        case "$v" in
        SKOGAI_BIN | SKOGAI_LIB | SKOGAI_TEST_*) ;;
        *) unset "$v" ;;
        esac
    done

    export SKOGAI_LIB="${SKOGAI_LIB:-$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)}"
    if [[ -n ${SKOGAI_TEST_COMMANDS:-} ]]; then
        export SKOGAI_COMMANDS="$SKOGAI_TEST_COMMANDS"
    fi

    export SKOGAI_SYSTEM_DIR="$BATS_TEST_TMPDIR/system"
    export SKOGAI_CONFIG_DIR="$BATS_TEST_TMPDIR/config"
    export SKOGAI_STATE_DIR="$BATS_TEST_TMPDIR/state"
    REPO="$BATS_TEST_TMPDIR/repo"
    LOCAL="$REPO/.skogai"
    mkdir -p "$SKOGAI_SYSTEM_DIR" "$SKOGAI_CONFIG_DIR" "$SKOGAI_STATE_DIR" "$REPO"
    cd "$REPO" || return 1
    git init -q
}

setup() { skogai_setup; }

# Ensure skogai is on PATH when SKOGAI_BIN points to a specific binary.
if [[ -n ${SKOGAI_BIN:-} && $SKOGAI_BIN == */* ]]; then
    PATH="$(dirname -- "$SKOGAI_BIN"):$PATH"
    export PATH
fi

skogai() { "${SKOGAI_BIN:-skogai}" "$@"; }

# Executable path of the module under test, or of $1.
module_path() {
    if (($# == 0)) && [[ -n ${SKOGAI_TEST_MODULE_PATH:-} ]]; then
        printf '%s\n' "$SKOGAI_TEST_MODULE_PATH"
        return 0
    fi
    skogai module which "${1:-$SKOGAI_TEST_MODULE}"
}

# Directory of the module under test, or of $1.
module_dir() {
    if (($# == 0)) && [[ -n ${SKOGAI_TEST_MODULE_DIR:-} ]]; then
        printf '%s\n' "$SKOGAI_TEST_MODULE_DIR"
        return 0
    fi
    local p
    p="$(module_path "$@")" || return 1
    dirname -- "$p"
}

assert_status() {
    # shellcheck disable=SC2154
    [[ $status -eq $1 ]] || {
        printf 'expected exit %s, got %s\n%s\n' "$1" "$status" "$output" >&2
        return 1
    }
}

assert_output_has() {
    # shellcheck disable=SC2154
    [[ $output == *"$1"* ]] || {
        printf 'output lacks: %s\n---\n%s\n' "$1" "$output" >&2
        return 1
    }
}

refute_output_has() {
    # shellcheck disable=SC2154
    [[ $output != *"$1"* ]] || {
        printf 'output has: %s\n---\n%s\n' "$1" "$output" >&2
        return 1
    }
}

assert_file() {
    [[ -f $1 ]] || {
        printf 'no file: %s\n' "$1" >&2
        return 1
    }
}

assert_dir() {
    [[ -d $1 ]] || {
        printf 'no directory: %s\n' "$1" >&2
        return 1
    }
}

refute_file() {
    [[ ! -e $1 ]] || {
        printf 'unexpected path exists: %s\n' "$1" >&2
        return 1
    }
}
