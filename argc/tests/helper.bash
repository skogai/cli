# shellcheck shell=bash disable=SC2034 # RUST is read by the tests
# Every test runs in its own git repo with its own layers, so nothing outside BATS_TEST_TMPDIR
# is read or written.

ARGC_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO_ROOT="$(dirname "$ARGC_ROOT")"

setup() {
    local var rust="${SKOGAI_RUST:-}"
    for var in $(compgen -e | grep -E '^(SKOGAI|ARGC_|XDG_)'); do unset "$var"; done
    [[ -z $rust ]] || export SKOGAI_RUST="$rust"
    unset NO_COLOR
    export HOME="$BATS_TEST_TMPDIR/home" XDG_CACHE_HOME="$BATS_FILE_TMPDIR/cache"
    export SKOGAI_SYSTEM_DIR="$BATS_TEST_TMPDIR/system"
    REPO="$BATS_TEST_TMPDIR/repo"
    LOCAL="$REPO/.skogai"
    mkdir -p "$HOME" "$REPO/.git" "$LOCAL/commands"
    cd "$REPO" || return
}

skogai() { "$ARGC_ROOT/bin/skogai" "$@"; }

# The Rust build to compare with; tests that need it are skipped without one.
need_rust() {
    local bin
    for bin in "${SKOGAI_RUST:-}" "${CARGO_TARGET_DIR:-$REPO_ROOT/target}/debug/skogai" /tmp/skogai-cli-target/debug/skogai; do
        [[ -n $bin && -x $bin ]] && RUST="$bin" && return
    done
    skip "no Rust build of skogai (cargo build, or set SKOGAI_RUST)"
}

# Values argc offers for the last word of a skogai command line, one per line.
complete() {
    argc --argc-compgen fish "$ARGC_ROOT/bin/skogai" skogai "$@" | cut -f1
}

# Run log with a finished, a rejected and an interrupted run, and a broken line.
write_log() {
    export SKOGAI_LOG="$BATS_TEST_TMPDIR/run.jsonl"
    cat >"$SKOGAI_LOG" <<'LOG'
{"run":"c0de0001-aaaa","event":"check","module":"hello","revision":"r1","ts":"2026-01-01T00:00:01Z"}
{"run":"c0de0001-aaaa","event":"end","module":"hello","ts":"2026-01-01T00:00:02Z","outcome":"ok","input":{"verdict":"applied","changed":["a.txt"]}}
{"run":"c0de0002-bbbb","event":"check","module":"hello","ts":"2026-01-02T00:00:01Z"}
{"run":"d00d0003-cccc","event":"check","module":"other","ts":"2026-01-03T00:00:01Z"}
not json
{"run":"d00d0003-cccc","event":"end","module":"other","ts":"2026-01-03T00:00:02Z","outcome":"rejected","input":{"verdict":"invalid"}}
LOG
}

# make_module <dir> <name> [description]: a small argc module.
make_module() {
    mkdir -p "$1"
    cat >"$1/skogai-$2" <<MOD
#!/usr/bin/env bash
# @describe ${3:-The $2 module}
# @meta effect read
# @flag --json \$SKOGAI_JSON
# @env SKOGAI_${2^^}_MODE[=fast|slow]  How it runs
# @arg name[?\`_choice_name\`]  Who
main() { echo "$2 from ${3:-here}: \${argc_name:-nobody} mode=\$SKOGAI_${2^^}_MODE json=\${argc_json:-0}"; }
_choice_name() { printf 'ada\tFirst\nbob\tSecond\n'; }
eval "\$(argc --argc-eval "\$0" "\$@")"
MOD
    chmod +x "$1/skogai-$2"
}
