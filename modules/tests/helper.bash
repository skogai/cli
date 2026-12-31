# shellcheck shell=bash disable=SC2034
# Shared test helper for modules/tests/{config,module}.bats.
# Uses real lib/ when present (after merge or via SKOGAI_LIB), and falls back to an
# isolated contract-compliant shim inside BATS_TEST_TMPDIR when running standalone.

MODULES_DIR="$(cd -P "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO_ROOT="$(dirname "$MODULES_DIR")"

modules_setup() {
    local var
    local saved_lib="${SKOGAI_LIB:-}"
    for var in $(compgen -e | grep -E '^(SKOGAI|ARGC_|XDG_)' || true); do
        unset "$var"
    done
    unset NO_COLOR

    export HOME="$BATS_TEST_TMPDIR/home"
    export XDG_CONFIG_HOME="$HOME/.config"
    export XDG_STATE_HOME="$HOME/.local/state"
    export XDG_CACHE_HOME="$BATS_TEST_TMPDIR/cache"
    export SKOGAI_SYSTEM_DIR="$BATS_TEST_TMPDIR/system"
    export SKOGAI_CONFIG_DIR="$BATS_TEST_TMPDIR/config"
    export SKOGAI_STATE_DIR="$BATS_TEST_TMPDIR/state"

    REPO="$BATS_TEST_TMPDIR/repo"
    LOCAL="$REPO/.skogai"
    export SKOGAI_LOCAL_DIR="$LOCAL"
    mkdir -p "$HOME" "$SKOGAI_SYSTEM_DIR/commands" "$SKOGAI_CONFIG_DIR/commands" "$SKOGAI_STATE_DIR" "$REPO/.git" "$LOCAL/commands"

    if [[ -n $saved_lib && -f $saved_lib/module.sh && -f $saved_lib/runtime.sh ]]; then
        export SKOGAI_LIB="$saved_lib"
    elif [[ -f $REPO_ROOT/lib/module.sh && -f $REPO_ROOT/lib/runtime.sh ]]; then
        export SKOGAI_LIB="$REPO_ROOT/lib"
    else
        _build_fallback_lib "$BATS_TEST_TMPDIR/shim"
        export SKOGAI_LIB="$BATS_TEST_TMPDIR/shim/lib"
    fi

    cd "$REPO" || return 1
}

run_config() { "$MODULES_DIR/skogai-config" "$@"; }
run_module() { "$MODULES_DIR/skogai-module" "$@"; }

make_file_module() {
    local dir="$1" name="$2"
    local desc="${3:-The $name module}"
    local key="SKOGAI_${name^^}"
    key="${key//-/_}"
    mkdir -p "$dir"
    cat >"$dir/skogai-$name" <<EOF
#!/usr/bin/env bash
# @describe $desc
# @meta version 0.1.0
# @meta effect read
# @meta require-tools argc
# @meta check run
# @env ${key}_MODE[=fast|slow]  How it runs
# @cmd Run the module
# @meta effect read
# @arg target[?\`_choice_target\`]  Who
run() {
    printf '%s mode=%s\n' "\${argc_target:-world}" "\${${key}_MODE:-fast}"
}
_choice_target() {
    printf 'ada\tFirst\nbob\tSecond\n'
}
# shellcheck source=/dev/null
source "\${SKOGAI_LIB:?run via skogai}/module.sh"
skogai_exec "\$0" "\$@"
EOF
    chmod +x "$dir/skogai-$name"
}

make_folder_module() {
    local base="$1" name="$2"
    local entry="${3:-skogai-$name}" desc="${4:-The $name folder module}"
    local key="SKOGAI_${name^^}"
    key="${key//-/_}"
    mkdir -p "$base/$name/tests"
    cat >"$base/$name/$entry" <<EOF
#!/usr/bin/env bash
# @describe $desc
# @meta version 0.2.0
# @meta effect write
# @meta require-tools argc
# @meta require-secrets ${name^^}_TOKEN
# @meta requires config
# @meta check ping
# @env ${key}_LEVEL[=info|debug]  Verbosity level
# @cmd Check health
# @meta effect read
ping() {
    printf 'pong:%s\n' "\${${key}_LEVEL:-info}"
}
# shellcheck source=/dev/null
source "\${SKOGAI_LIB:?run via skogai}/module.sh"
skogai_exec "\$0" "\$@"
EOF
    chmod +x "$base/$name/$entry"
    cat >"$base/$name/tests/$name.bats" <<EOF
#!/usr/bin/env bats
@test "$name smoke" {
    [[ -n "\${SKOGAI_TEST_MODULE:-}" ]]
}
EOF
}

# Build a minimal contract-compliant lib/ shim inside $1 when lib/ is not yet merged.
_build_fallback_lib() {
    local root="$1"
    mkdir -p "$root/lib/test"
    ln -s "$MODULES_DIR" "$root/modules"
    cp "$REPO_ROOT/argc/lib/effects.jq" "$root/lib/effects.jq"
    cp "$REPO_ROOT/argc/lib/argc-to-usage.jq" "$root/lib/argc-to-usage.jq"

    cat >"$root/lib/module.sh" <<'EOF'
# shellcheck shell=bash
skogai_is_json() {
    case "${argc_json:-${SKOGAI_JSON:-}}" in
    1 | true) return 0 ;;
    *) return 1 ;;
    esac
}
skogai_die() {
    local code="$1"
    shift
    if skogai_is_json; then
        jq -cn --arg error "$*" --argjson code "$code" '{error: $error, code: $code}' >&2
    else
        printf 'error: %s\n' "$*" >&2
    fi
    exit "$code"
}
skogai_data_dir() {
    printf '%s\n' "${SKOGAI_MODULE_DIR:-$(dirname "$(realpath "${BASH_SOURCE[1]:-$0}")")}"
}
skogai_atomic_write() {
    local dest="$1" dir tmp mode=644
    dir="$(dirname "$dest")"
    mkdir -p "$dir" || skogai_die 4 "cannot create directory $dir"
    if [[ -e $dest ]]; then
        mode="$(stat -c '%a' "$dest" 2>/dev/null || printf '644')"
    fi
    tmp="$(mktemp "$dest.XXXXXX")" || skogai_die 4 "cannot create temp file for $dest"
    if ! cat >"$tmp"; then
        rm -f "$tmp"
        skogai_die 4 "cannot write $dest"
    fi
    chmod "$mode" "$tmp" && mv "$tmp" "$dest" || { rm -f "$tmp"; skogai_die 4 "cannot write $dest"; }
}
skogai_valid_name() {
    local value="${1:-}"
    if [[ -n ${ARGC_COMPGEN:-} ]]; then return 0; fi
    if [[ $value =~ ^[a-z][a-z0-9-]*$ ]]; then
        printf '%s\n' "$value"
        return 0
    fi
    printf 'a name matching ^[a-z][a-z0-9-]*$\n'
    return 1
}
skogai_valid_int() {
    local value="${1:-}" min="$2" max="${3:-}"
    if [[ -n ${ARGC_COMPGEN:-} ]]; then
        (($# < 4)) || printf '%s\n' "${@:4}"
        return 0
    fi
    if [[ $value =~ ^[0-9]{1,15}$ ]] && ((10#$value >= min && 10#$value <= ${max:-10#$value})); then
        printf '%s\n' "$value"
        return 0
    fi
    printf 'an integer from %s to %s\n' "$min" "${max:-inf}"
    return 1
}
skogai_require_secrets() {
    local missing=() v
    for v in "$@"; do [[ -n ${!v:-} ]] || missing+=("$v"); done
    ((${#missing[@]} == 0)) || skogai_die 1 "missing secrets: ${missing[*]}"
}
skogai_exec() {
    local script="$1" argc_code rc
    shift
    argc_code="$(argc --argc-eval "$script" "$@")" && rc=0 || rc=$?
    if ((rc != 0)); then exit "$rc"; fi
    if [[ $argc_code == "command cat >&2"*$'\nexit 1' ]]; then
        argc_code="${argc_code%1}2"
    elif [[ $# -eq 0 && $argc_code == *"exit 0" && $argc_code != *"_argc_run"* ]]; then
        argc_code="{ ${argc_code%exit 0}; } >&2; exit 2"
    fi
    eval "$argc_code"
}
EOF

    cat >"$root/lib/runtime.sh" <<'EOF'
# shellcheck shell=bash disable=SC2034
SKOGAI_RESERVED=" usage manpage env doctor commands log events plugin update smallhours help "
SKOGAI_EFFECTS="read write destructive"
SKOGAI_LIB="${SKOGAI_LIB:-$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"

skogai_context() {
    local home="${HOME:-}"
    export SKOGAI_LOCAL_DIR="${SKOGAI_LOCAL_DIR:-$PWD/.skogai}"
    export SKOGAI_CONFIG_DIR="${SKOGAI_CONFIG_DIR:-${XDG_CONFIG_HOME:-$home/.config}/skogai}"
    export SKOGAI_STATE_DIR="${SKOGAI_STATE_DIR:-${XDG_STATE_HOME:-$home/.local/state}/skogai}"
    export SKOGAI_SYSTEM_DIR="${SKOGAI_SYSTEM_DIR:-/etc/skogai}"
}
skogai_config_file() {
    case "$1" in
    local) REPLY="$SKOGAI_LOCAL_DIR/skogai.env" ;;
    config) REPLY="$SKOGAI_CONFIG_DIR/skogai.env" ;;
    system) REPLY="$SKOGAI_SYSTEM_DIR/skogai.env" ;;
    *) return 1 ;;
    esac
}
skogai_config_key() {
    [[ $1 =~ ^SKOGAI_[A-Z0-9]+_[A-Z0-9_]+$ ]] || return 1
    case "$1" in
    SKOGAI_LOCAL_DIR | SKOGAI_CONFIG_DIR | SKOGAI_STATE_DIR | SKOGAI_SYSTEM_DIR | \
    SKOGAI_COMMANDS | SKOGAI_LOG | SKOGAI_JSON | SKOGAI_QUIET | SKOGAI_VERBOSE | \
    SKOGAI_COLOR | SKOGAI_AGENT | SKOGAI_LIB | SKOGAI_MODULE | SKOGAI_MODULE_DIR | SKOGAI_ARGC_*)
        return 1 ;;
    esac
}
skogai_config_read() {
    local line
    [[ -f $1 ]] || return 0
    while IFS= read -r line || [[ -n $line ]]; do
        [[ $line == *=* ]] && skogai_config_key "${line%%=*}" && printf '%s\n' "$line"
    done <"$1"
}
skogai_layers() {
    local dir IFS=:
    for dir in ${SKOGAI_COMMANDS:-}; do [[ -z $dir ]] || printf 'env\t%s\n' "$dir"; done
    printf 'local\t%s\n' "$SKOGAI_LOCAL_DIR/commands"
    printf 'config\t%s\n' "$SKOGAI_CONFIG_DIR/commands"
    printf 'system\t%s\n' "$SKOGAI_SYSTEM_DIR/commands"
    for dir in ${PATH:-}; do [[ -z $dir ]] || printf 'path\t%s\n' "$dir"; done
    printf 'shipped\t%s\n' "${SKOGAI_LIB%/*}/modules"
}
skogai_modules() {
    local only="${1:-}" layer dir seen entry file name mod_dir by
    local -a visited=() entries=()
    local -A winner=()
    local LC_ALL=C
    shopt -s nullglob
    while IFS=$'\t' read -r layer dir; do
        [[ -z $only || $layer == "$only" ]] || continue
        [[ -d $dir ]] || continue
        for seen in "${visited[@]}"; do [[ $dir -ef $seen ]] && continue 2; done
        visited+=("$dir")
        if [[ $layer == path ]]; then
            entries=("${dir%/}"/skogai-*)
            for file in "${entries[@]}"; do
                name="${file##*/skogai-}"
                [[ $name =~ ^[a-z][a-z0-9-]*$ && -f $file && -x $file ]] || continue
                by="${winner[$name]:-}"
                [[ $SKOGAI_RESERVED != *" $name "* ]] || by=builtin
                [[ -n $by ]] || winner[$name]="$file"
                printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$layer" "$file" "$dir" "$by"
            done
        else
            for entry in "${dir%/}"/*; do
                if [[ -f $entry && -x $entry && ${entry##*/} == skogai-* ]]; then
                    name="${entry##*/skogai-}"
                    [[ $name =~ ^[a-z][a-z0-9-]*$ ]] || continue
                    mod_dir="$dir"
                    [[ ! -d ${dir%/}/$name ]] || mod_dir="${dir%/}/$name"
                    by="${winner[$name]:-}"
                    [[ $SKOGAI_RESERVED != *" $name "* ]] || by=builtin
                    [[ -n $by ]] || winner[$name]="$entry"
                    printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$layer" "$entry" "$mod_dir" "$by"
                elif [[ -d $entry ]]; then
                    name="${entry##*/}"
                    [[ $name =~ ^[a-z][a-z0-9-]*$ ]] || continue
                    file=""
                    if [[ -f $entry/skogai-$name && -x $entry/skogai-$name ]]; then
                        file="$entry/skogai-$name"
                    elif [[ -f $entry/argc.sh && -x $entry/argc.sh ]]; then
                        file="$entry/argc.sh"
                    else
                        continue
                    fi
                    by="${winner[$name]:-}"
                    [[ $SKOGAI_RESERVED != *" $name "* ]] || by=builtin
                    [[ -n $by ]] || winner[$name]="$file"
                    printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$layer" "$file" "$entry" "$by"
                fi
            done
        fi
    done < <(skogai_layers)
    shopt -u nullglob
}
skogai_module_path() {
    local name layer path dir by
    while IFS=$'\t' read -r name layer path dir by; do
        [[ $name == "$1" && -z $by ]] && REPLY="$path" REPLY_DIR="$dir" REPLY_LAYER="$layer" && return 0
    done < <(skogai_modules "${2:-}")
    return 1
}
skogai_is_argc() {
    LC_ALL=C grep -qE -- '--argc-eval|skogai_exec' "$1" 2>/dev/null
}
EOF

    cat >"$root/lib/test/helper.bash" <<'EOF'
# shellcheck shell=bash
skogai_setup() { :; }
setup() { skogai_setup; }
assert_status() { [[ $status -eq $1 ]]; }
EOF
    cat >"$root/lib/test/contract.bats" <<'EOF'
#!/usr/bin/env bats
@test "shim contract: SKOGAI_TEST_MODULE is set" {
    [[ -n "${SKOGAI_TEST_MODULE:-}" ]]
}
EOF
}
