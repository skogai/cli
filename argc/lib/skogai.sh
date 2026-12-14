# shellcheck shell=bash disable=SC2034 # variables set here are read by the scripts that source it
# Shared by the launcher, the core and the modules that manage other modules.
# Everything here runs on every TAB, so it stays in bash builtins and forks only to build a farm.

# Names the core owns. A module with one of these names is never run.
SKOGAI_RESERVED=" usage manpage env doctor commands log help "
# The module contract lives next to the module it describes, at `skogai module check`.
SKOGAI_EFFECTS="read write destructive"

SKOGAI_ARGC_ROOT="$(cd -P "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# --- context -----------------------------------------------------------------

# Nearest ancestor of cwd that has $1 (any kind) or, with -d/-f first, that kind. Sets REPLY.
_skogai_ancestor() {
    local op=-e dir
    case "$1" in -d | -f) op="$1" && shift ;; esac
    dir="$(pwd -P)"
    while :; do
        if test "$op" "${dir%/}/$1"; then REPLY="$dir" && return 0; fi
        [[ $dir == / || -z $dir ]] && break
        dir="${dir%/*}"
        dir="${dir:-/}"
    done
    REPLY=""
    return 1
}

# Set one context variable unless the caller did, and remember where it came from.
_skogai_default() {
    local key="$1" value="$2"
    if [[ -n ${!key:-} ]]; then
        SKOGAI_SOURCE[$key]="env"
    else
        SKOGAI_SOURCE[$key]=default
        [[ -z $value ]] || export "$key=$value"
    fi
}

# Resolve the SKOGAI* context exactly as src/context.rs does, and export what was unset.
declare -gA SKOGAI_SOURCE=()
skogai_context() {
    local git="" hub="" local_dir home="${HOME:-${USERPROFILE:-}}" cwd
    cwd="$(pwd -P)"
    _skogai_ancestor .git && git="$REPLY"
    if _skogai_ancestor -f .skogai/config/mise.toml || _skogai_ancestor -d .skogai; then hub="$REPLY"; fi
    _skogai_default SKOGAI "$hub"

    if [[ -n $git ]]; then
        local_dir="${git%/}/.skogai"
    elif [[ -e $cwd/.skogai || -z ${SKOGAI:-} ]]; then
        local_dir="$cwd/.skogai"
    else
        local_dir="$SKOGAI/.skogai"
    fi
    _skogai_default SKOGAI_LOCAL_DIR "$local_dir"
    [[ $SKOGAI_LOCAL_DIR == /* ]] || export SKOGAI_LOCAL_DIR="${git:-$cwd}/$SKOGAI_LOCAL_DIR"

    _skogai_default SKOGAI_CONFIG_DIR "${XDG_CONFIG_HOME:-$home/.config}/skogai"
    _skogai_default SKOGAI_STATE_DIR "${XDG_STATE_HOME:-$home/.local/state}/skogai"
    _skogai_default SKOGAI_SYSTEM_DIR /etc/skogai
    SKOGAI_GIT_ROOT="$git"
}

# The config file of a layer. Sets REPLY.
skogai_config_file() {
    case "$1" in
    local) REPLY="$SKOGAI_LOCAL_DIR/skogai.env" ;;
    config) REPLY="$SKOGAI_CONFIG_DIR/skogai.env" ;;
    system) REPLY="$SKOGAI_SYSTEM_DIR/skogai.env" ;;
    *) return 1 ;;
    esac
}

# Whether a key may come from a config file. A repo's .skogai/ is not trusted with PATH or
# LD_PRELOAD, nor with where commands are looked up, which is why this is not `@meta dotenv`.
skogai_config_key() {
    [[ $1 =~ ^SKOGAI_[A-Z0-9]+_[A-Z0-9_]+$ ]] || return 1
    case "$1" in
    SKOGAI_LOCAL_DIR | SKOGAI_CONFIG_DIR | SKOGAI_STATE_DIR | SKOGAI_SYSTEM_DIR | SKOGAI_ARGC_*) return 1 ;;
    esac
}

# Print the KEY=VALUE lines of a config file that skogai would honour.
skogai_config_read() {
    local line
    [[ -f $1 ]] || return 0
    while IFS= read -r line || [[ -n $line ]]; do
        [[ $line == *=* ]] && skogai_config_key "${line%%=*}" && printf '%s\n' "$line"
    done <"$1"
    return 0
}

# Export the config layers, nearest first; the environment always wins.
skogai_load_config() {
    local layer line
    for layer in local config system; do
        skogai_config_file "$layer"
        [[ -f $REPLY ]] || continue
        while IFS= read -r line; do
            [[ -v ${line%%=*} ]] || export "${line?}"
        done < <(skogai_config_read "$REPLY")
    done
}

# --- modules -----------------------------------------------------------------

# Print `layer<TAB>dir` for every place modules are looked for, nearest first.
skogai_layers() {
    local dir IFS=:
    for dir in ${SKOGAI_COMMANDS:-}; do [[ -z $dir ]] || printf 'env\t%s\n' "$dir"; done
    printf 'local\t%s\n' "$SKOGAI_LOCAL_DIR/commands"
    printf 'config\t%s\n' "$SKOGAI_CONFIG_DIR/commands"
    printf 'system\t%s\n' "$SKOGAI_SYSTEM_DIR/commands"
    for dir in ${PATH:-}; do [[ -z $dir ]] || printf 'path\t%s\n' "$dir"; done
    printf 'shipped\t%s\n' "$SKOGAI_ARGC_ROOT/modules"
}

# Print `name<TAB>layer<TAB>path<TAB>shadowed_by` for every skogai-<name> executable. The first
# one by a name is active (empty shadowed_by). With $1, only that layer is looked at.
skogai_modules() {
    local only="${1:-}" layer dir seen file name by
    local -a visited=() files=()
    local -A winner=()
    local LC_ALL=C
    shopt -s nullglob
    while IFS=$'\t' read -r layer dir; do
        [[ -z $only || $layer == "$only" ]] || continue
        files=("${dir%/}"/skogai-*)
        # Few of the directories on PATH hold a module, so only those are compared.
        ((${#files[@]})) || continue
        for seen in "${visited[@]}"; do [[ $dir -ef $seen ]] && continue 2; done
        visited+=("$dir")
        for file in "${files[@]}"; do
            name="${file##*/skogai-}"
            [[ $name =~ ^[a-z][a-z0-9-]*$ && -f $file && -x $file ]] || continue
            by="${winner[$name]:-}"
            [[ $SKOGAI_RESERVED != *" $name "* ]] || by=builtin
            [[ -n $by ]] || winner[$name]="$file"
            printf '%s\t%s\t%s\t%s\n' "$name" "$layer" "$file" "$by"
        done
    done < <(skogai_layers)
    shopt -u nullglob
}

# Path of the active module $1. Sets REPLY, and REPLY_LAYER.
skogai_module_path() {
    local name layer path by
    while IFS=$'\t' read -r name layer path by; do
        [[ $name == "$1" && -z $by ]] && REPLY="$path" REPLY_LAYER="$layer" && return 0
    done < <(skogai_modules "${2:-}")
    return 1
}

# Whether a file is an argc script: the one thing a module has to be.
skogai_is_argc() {
    LC_ALL=C grep -qF -- '--argc-eval' "$1" 2>/dev/null
}

# --- the farm ----------------------------------------------------------------

# argc finds external subcommands only beside the script it runs. The farm is that directory:
# the core plus one entry per active module, whatever layer it came from. An argc module is a
# symlink. Anything else gets a stub that describes it to argc and execs the real file.
# Sets REPLY to the directory. One farm per distinct set of modules, rebuilt when a file changed.
skogai_farm() {
    local name layer path by list="" farm tmp fresh=1
    local -a names=() paths=()
    while IFS=$'\t' read -r name layer path by; do
        [[ -z $by ]] || continue
        names+=("$name") paths+=("$path")
        list+="$name $path"$'\n'
    done < <(skogai_modules "${1:-}")
    farm="$(cksum <<<"$SKOGAI_ARGC_ROOT $list")"
    farm="${XDG_CACHE_HOME:-$HOME/.cache}/skogai/argc/${farm// /-}"

    if [[ -e $farm/.built ]]; then
        [[ $SKOGAI_ARGC_ROOT/lib/usage-to-argc.jq -nt $farm/.built ]] && fresh=0
        for path in "${paths[@]}"; do
            [[ $path -nt $farm/.built || $path.usage.kdl -nt $farm/.built ]] && fresh=0 && break
        done
        ((fresh)) && REPLY="$farm" && return 0
    fi

    mkdir -p "${farm%/*}"
    tmp="$(mktemp -d "$farm.XXXXXX")" || return 1
    ln -s "$SKOGAI_ARGC_ROOT/core/skogai" "$tmp/skogai"
    local i
    for i in "${!names[@]}"; do
        if skogai_is_argc "${paths[i]}"; then
            ln -s "${paths[i]}" "$tmp/skogai-${names[i]}"
        else
            skogai_stub "${names[i]}" "${paths[i]}" >"$tmp/skogai-${names[i]}"
            chmod +x "$tmp/skogai-${names[i]}"
        fi
    done
    : >"$tmp/.built"
    # A rename is the only step another process can see half done, so swap whole directories.
    if ! mv -T "$tmp" "$farm" 2>/dev/null; then
        mv -T "$farm" "$tmp.old" 2>/dev/null
        mv -T "$tmp" "$farm" 2>/dev/null || rm -rf "$tmp"
        rm -rf "$tmp.old"
    fi
    REPLY="$farm"
}

# The usage spec of an executable that is not an argc script, as `usage generate json` prints it.
# Same sources, in the same order, as src/extspec.rs.
_skogai_foreign_spec() {
    local path="$1" sidecar="$1.usage.kdl" kdl
    # A link into a PATH directory takes the sidecar of the real file along.
    [[ -f $sidecar ]] || sidecar="$(realpath "$path").usage.kdl"
    command -v usage >/dev/null && command -v jq >/dev/null || return 1
    if [[ -f $sidecar ]]; then
        usage generate json --spec "bin skogai"$'\n'"$(<"$sidecar")" 2>/dev/null && return
    fi
    if LC_ALL=C grep -qE '^[[:space:]]*#USAGE' "$path" 2>/dev/null; then
        usage generate json --file "$path" 2>/dev/null && return
    fi
    kdl="$(timeout 2 "$path" --usage </dev/null 2>/dev/null)" || return 1
    [[ $kdl == *"cmd "* ]] && usage generate json --spec "bin skogai"$'\n'"$kdl" 2>/dev/null
}

# An argc script that stands in for a foreign executable: argc reads its tags for help and
# completion, running it execs the real thing with the arguments untouched.
skogai_stub() {
    local name="$1" path="$2" spec=""
    spec="$(_skogai_foreign_spec "$path")" &&
        spec="$(jq -r --arg name "$name" -f "$SKOGAI_ARGC_ROOT/lib/usage-to-argc.jq" <<<"$spec" 2>/dev/null)" || spec=""
    printf '#!/usr/bin/env bash\n# Generated by skogai_stub from %q\n' "$path"
    # shellcheck disable=SC2016 # expanded when the stub runs
    printf '[[ ${1:-} == ___internal___ ]] || exec %q "$@"\n' "$path"
    if [[ -n $spec ]]; then
        printf '%s\n' "$spec"
    else
        printf '# @describe External command (no usage spec)\n# @arg args~  Passed through\nmain() { :; }\n'
    fi
    # shellcheck disable=SC2016
    printf 'eval "$(argc --argc-eval "$0" "$@")"\n'
}

# --- completion --------------------------------------------------------------

# skogai_complete argc|usage <script> <name> <word>...: what argc would offer for the last word.
#
# `argc` prints it as choice-function output, so one argc script can hand a word to another.
# The formats are the same except that `generic` does not say which part of the word argc
# already consumed (`--color=`, `a,b,`). That split is recovered here: the filter is the
# longest rest of the word that some candidate starts with.
# `usage` prints `value:description` with whole words, the way `complete run=` wants them.
skogai_complete() {
    local format="$1"
    shift
    argc --argc-compgen generic "$@" 2>/dev/null | tr '\0' '\001' |
        FORMAT="$format" WORD="${!#}" awk -F '\t' '
        function emit(s,  p) { if (split(s, p, "\001") > 1) printf "%s%c%s\n", p[1], 0, p[2]; else print s }
        BEGIN { word = ENVIRON["WORD"]; usage = ENVIRON["FORMAT"] == "usage" }
        $1 ~ /^__argc_prefix=/ { next }
        $1 ~ /^__argc_filter=/ { filter = substr($1, 15); known = 1; next }
        $1 ~ /^__argc_/ { control[++m] = $1; next }
        { line[++n] = $0; value[n] = $1; sub(/\001.*/, "", value[n]); text[n] = $3 }
        END {
            for (i = 1; i <= length(word) + 1 && !known; i++) {
                rest = substr(word, i)
                for (j = 1; j <= n; j++) if (index(value[j], rest) == 1) { filter = rest; known = 1; break }
            }
            if (!known) {
                filter = word
                if (word ~ /^--?[^=]+=/) sub(/^[^=]*=/, "", filter)
                else if (word ~ /^[+@]/) filter = substr(word, 2)
            }
            prefix = substr(word, 1, length(word) - length(filter))
            if (usage) {
                for (j = 1; j <= n; j++) {
                    whole = prefix value[j]
                    gsub(/:/, "\\:", whole)
                    print whole (text[j] == "" ? "" : ":" text[j])
                }
                exit
            }
            print "__argc_prefix=" prefix
            print "__argc_filter=" filter
            for (j = 1; j <= n; j++) emit(line[j])
            for (j = 1; j <= m; j++) emit(control[j])
        }'
}

# --- validation --------------------------------------------------------------

# argc validates a value by membership in a list, and the list may come from a function that
# sees the value. So a validator is a choice function that echoes the value when it is good and
# a hint when it is not: the hint lands in argc's "[possible values: …]".
#   # @option --limit[`_valid_limit`] <N>
#   _valid_limit() { skogai_valid_int "$argc_limit" 0 "" 10 50 100; }
# Arguments: value, min, max (empty for no bound), then values to suggest on TAB.
skogai_valid_int() {
    local value="${1:-}" min="$2" max="${3:-}"
    if [[ -n ${ARGC_COMPGEN:-} ]]; then
        (($# < 4)) || printf '%s\n' "${@:4}"
    elif [[ $value =~ ^[0-9]{1,15}$ ]] && ((10#$value >= min && 10#$value <= ${max:-10#$value})); then
        printf '%s\n' "$value"
    elif [[ -n $max ]]; then
        printf 'an integer from %s to %s\n' "$min" "$max"
    else
        printf 'an integer, %s or more\n' "$min"
    fi
}

skogai_die() {
    local code="$1"
    shift
    printf 'error: %s\n' "$*" >&2
    exit "$code"
}
