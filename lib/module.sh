# shellcheck shell=bash
# Shipped bash stdlib for SkogAI argc modules.
# Source in one line: `source "${SKOGAI_LIB:?run via skogai}/module.sh"`

# Return 0 when JSON output is requested via --json ($argc_json) or SKOGAI_JSON.
skogai_is_json() {
    case "${argc_json:-}" in
    1 | true) return 0 ;;
    esac
    case "${SKOGAI_JSON:-}" in
    1 | true) return 0 ;;
    esac
    return 1
}

_skogai_json_escape() {
    local s="$1"
    s="${s//\\/\\\\}"
    s="${s//\"/\\\"}"
    s="${s//$'\n'/\\n}"
    s="${s//$'\r'/\\r}"
    s="${s//$'\t'/\\t}"
    printf '%s' "$s"
}

# Print an error to stderr (or compact JSON when skogai_is_json) and exit <code>.
skogai_die() {
    local code="${1:-1}"
    shift || true
    [[ $code =~ ^[0-9]+$ ]] || code=1
    local msg="$*"
    if skogai_is_json; then
        printf '{"error":"%s","code":%d}\n' "$(_skogai_json_escape "$msg")" "$code" >&2
    else
        printf 'error: %s\n' "$msg" >&2
    fi
    exit "$code"
}

# Dispatch an argc script with SkogAI's exit-code contract:
#   - rejected command line (argc exit 1) -> exit 2
#   - no-command help (subcommands with no main/default) -> stderr + exit 2
#   - missing require-tools / runtime failures stay exit 1
skogai_exec() {
    local _skogai_exec_code
    _skogai_exec_code="$(argc --argc-eval "$1" "${@:2}")" || exit $?
    if [[ $_skogai_exec_code == "command cat >&2"*$'\nexit 1' ]]; then
        _skogai_exec_code="${_skogai_exec_code%1}2"
    elif (($# == 1)) && [[ $_skogai_exec_code == "command cat"*$'\nexit 0' ]]; then
        _skogai_exec_code="{ ${_skogai_exec_code%exit 0}} >&2; exit 2"
    fi
    eval "$_skogai_exec_code"
}

# Print the module's data directory: SKOGAI_MODULE_DIR if set, else the script's resolved dir.
skogai_data_dir() {
    if [[ -n ${SKOGAI_MODULE_DIR:-} ]]; then
        printf '%s\n' "$SKOGAI_MODULE_DIR"
        return 0
    fi
    local src="${BASH_SOURCE[${#BASH_SOURCE[@]}-1]:-$0}"
    local resolved
    if resolved="$(readlink -f -- "$src" 2>/dev/null)"; then
        dirname -- "$resolved"
    else
        (cd -P -- "$(dirname -- "$src")" && pwd)
    fi
}

# Atomically write stdin to <dest> via a temp file in the same directory.
# Preserves existing file mode or defaults to 0644; exits 4 via skogai_die on IO failure.
skogai_atomic_write() {
    local dest="${1:-}"
    [[ -n $dest ]] || skogai_die 2 "skogai_atomic_write: missing destination path"
    local dir base mode tmp
    dir="$(dirname -- "$dest")"
    base="$(basename -- "$dest")"
    mkdir -p -- "$dir" 2>/dev/null || skogai_die 4 "cannot create directory $dir"
    if [[ -e $dest ]]; then
        mode="$(stat -c '%a' -- "$dest" 2>/dev/null || stat -f '%Lp' -- "$dest" 2>/dev/null || printf '644')"
    else
        mode="644"
    fi
    tmp="$(mktemp "$dir/.${base}.XXXXXX" 2>/dev/null)" || skogai_die 4 "cannot write $dest"
    if ! cat >"$tmp" 2>/dev/null || ! chmod "$mode" -- "$tmp" 2>/dev/null || ! mv -f -- "$tmp" "$dest" 2>/dev/null; then
        rm -f -- "$tmp" 2>/dev/null || true
        skogai_die 4 "cannot write $dest"
    fi
}

# Integer choice-validator / predicate.
# Usage: skogai_valid_int <val> <min> <max> [suggestions...]
# Empty <min> or <max> leaves that bound open.
skogai_valid_int() {
    local value="${1:-}" min="${2:-}" max="${3:-}" num=""
    if [[ -n ${ARGC_COMPGEN:-} ]]; then
        (($# < 4)) || printf '%s\n' "${@:4}"
        return 0
    fi
    if [[ $value =~ ^-([0-9]{1,15})$ ]]; then
        num=$((-10#${BASH_REMATCH[1]}))
    elif [[ $value =~ ^([0-9]{1,15})$ ]]; then
        num=$((10#${BASH_REMATCH[1]}))
    fi
    if [[ -n $num ]] && { [[ -z $min ]] || ((num >= min)); } && { [[ -z $max ]] || ((num <= max)); }; then
        printf '%s\n' "$value"
        return 0
    elif [[ -n $min && -n $max ]]; then
        printf 'an integer from %s to %s\n' "$min" "$max"
    elif [[ -n $min ]]; then
        printf 'an integer, %s or more\n' "$min"
    elif [[ -n $max ]]; then
        printf 'an integer, %s or less\n' "$max"
    else
        printf 'an integer\n'
    fi
    return 1
}

# Kebab-case identifier choice-validator / predicate (^[a-z][a-z0-9-]*$).
skogai_valid_name() {
    local value="${1:-}"
    if [[ -n ${ARGC_COMPGEN:-} ]]; then
        return 0
    fi
    if [[ $value =~ ^[a-z][a-z0-9-]*$ ]]; then
        printf '%s\n' "$value"
        return 0
    fi
    printf 'a name matching ^[a-z][a-z0-9-]*$\n'
    return 1
}

# Verify each named env var is set and non-empty; fail with exit 1 and actionable hint if not.
skogai_require_secrets() {
    local var
    local -a missing=()
    for var in "$@"; do
        [[ -n ${!var:-} ]] || missing+=("$var")
    done
    if ((${#missing[@]} > 0)); then
        local csv cmd="${SKOGAI_MODULE:-<command>}"
        csv="$(
            IFS=,
            printf '%s' "${missing[*]}"
        )"
        skogai_die 1 "missing required secrets: ${missing[*]} (hint: mise x --secrets ${csv} -- skogai ${cmd} ...)"
    fi
    return 0
}
