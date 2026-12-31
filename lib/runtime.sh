# shellcheck shell=bash disable=SC2034 # variables set here are read by the scripts that source it
# Shared discovery, context, config, and completion helpers for SkogAI framework modules.

# Core Rust built-ins matching src/ext.rs RESERVED_COMMANDS, excluding shipped
# framework modules (`config` and `module`, which live in modules/ and run via
# the shipped layer).
SKOGAI_RESERVED=" usage manpage env doctor commands log events plugin update smallhours help "
SKOGAI_EFFECTS="read write destructive"

SKOGAI_LIB="${SKOGAI_LIB:-$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)}"

# --- context -----------------------------------------------------------------

# Nearest ancestor of cwd that has $1 (any kind) or, with -d/-f first, that kind. Sets REPLY.
_skogai_ancestor() {
    local op=-e dir
    case "${1:-}" in -d | -f) op="$1" && shift ;; esac
    dir="$(pwd -P)"
    while :; do
        if test "$op" "${dir%/}/$1"; then
            REPLY="$dir"
            return 0
        fi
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
        SKOGAI_SOURCE[$key]="default"
        [[ -z $value ]] || export "$key=$value"
    fi
}

# Resolve SKOGAI* context matching src/context.rs, exporting what was unset.
declare -gA SKOGAI_SOURCE=()
skogai_context() {
    local git="" hub="" local_dir config_default state_default home="${HOME:-${USERPROFILE:-}}" cwd
    cwd="$(pwd -P)"
    if _skogai_ancestor .git; then
        git="$REPLY"
    fi
    if _skogai_ancestor -f .skogai/config/mise.toml || _skogai_ancestor -d .skogai; then
        hub="$REPLY"
    fi
    _skogai_default SKOGAI "$hub"

    if [[ -n $git ]]; then
        local_dir="${git%/}/.skogai"
    elif [[ -e ${cwd%/}/.skogai || -z ${SKOGAI:-} ]]; then
        local_dir="${cwd%/}/.skogai"
    else
        local_dir="${SKOGAI%/}/.skogai"
    fi
    _skogai_default SKOGAI_LOCAL_DIR "$local_dir"
    [[ $SKOGAI_LOCAL_DIR == /* ]] || export SKOGAI_LOCAL_DIR="${git:-$cwd}/$SKOGAI_LOCAL_DIR"

    if [[ -n ${XDG_CONFIG_HOME:-} ]]; then
        config_default="${XDG_CONFIG_HOME%/}/skogai"
    elif [[ -n $home ]]; then
        config_default="${home%/}/.config/skogai"
    else
        config_default=".config/skogai"
    fi
    _skogai_default SKOGAI_CONFIG_DIR "$config_default"

    if [[ -n ${XDG_STATE_HOME:-} ]]; then
        state_default="${XDG_STATE_HOME%/}/skogai"
    elif [[ -n $home ]]; then
        state_default="${home%/}/.local/state/skogai"
    else
        state_default=".local/state/skogai"
    fi
    _skogai_default SKOGAI_STATE_DIR "$state_default"

    _skogai_default SKOGAI_SYSTEM_DIR /etc/skogai
    SKOGAI_GIT_ROOT="$git"
}

# --- config ------------------------------------------------------------------

# The config file of a layer (local|config|system). Sets REPLY.
skogai_config_file() {
    case "${1:-}" in
    local) REPLY="${SKOGAI_LOCAL_DIR}/skogai.env" ;;
    config) REPLY="${SKOGAI_CONFIG_DIR}/skogai.env" ;;
    system) REPLY="${SKOGAI_SYSTEM_DIR}/skogai.env" ;;
    *)
        REPLY=""
        return 1
        ;;
    esac
}

# Strict allowlist for keys loaded from skogai.env.
# Mirrors src/ext.rs: only SKOGAI_<MOD>_<KEY>, never core/reserved vars.
skogai_config_key() {
    [[ ${1:-} =~ ^SKOGAI_[A-Z0-9]+_[A-Z0-9_]+$ ]] || return 1
    case "$1" in
    SKOGAI_LOCAL_DIR | SKOGAI_CONFIG_DIR | SKOGAI_STATE_DIR | SKOGAI_SYSTEM_DIR | \
        SKOGAI_COMMANDS | SKOGAI_LOG | SKOGAI_JSON | SKOGAI_QUIET | SKOGAI_VERBOSE | \
        SKOGAI_COLOR | SKOGAI_AGENT | SKOGAI_LIB | SKOGAI_MODULE | SKOGAI_MODULE_DIR | \
        SKOGAI_ARGC_*)
        return 1
        ;;
    esac
    return 0
}

# Print the allowed KEY=VALUE lines of a config file.
skogai_config_read() {
    local line
    [[ -f ${1:-} ]] || return 0
    while IFS= read -r line || [[ -n $line ]]; do
        line="${line%$'\r'}"
        if [[ $line == *=* ]] && skogai_config_key "${line%%=*}"; then
            printf '%s\n' "$line"
        fi
    done <"$1"
    return 0
}

# Export layered skogai.env files, nearest first; caller environment always wins.
skogai_load_config() {
    local layer line
    for layer in local config system; do
        skogai_config_file "$layer" || continue
        [[ -f $REPLY ]] || continue
        while IFS= read -r line; do
            [[ -v ${line%%=*} ]] || export "${line?}"
        done < <(skogai_config_read "$REPLY")
    done
}

# --- modules -----------------------------------------------------------------

# Print `layer<TAB>dir` for every module search layer, nearest first.
skogai_layers() {
    local dir lib_dir="${SKOGAI_LIB%/}"
    local -a dirs=()
    if [[ -n ${SKOGAI_COMMANDS:-} ]]; then
        IFS=: read -ra dirs <<<"$SKOGAI_COMMANDS"
        for dir in "${dirs[@]}"; do
            [[ -z $dir ]] || printf 'env\t%s\n' "$dir"
        done
    fi
    printf 'local\t%s\n' "${SKOGAI_LOCAL_DIR}/commands"
    printf 'config\t%s\n' "${SKOGAI_CONFIG_DIR}/commands"
    printf 'system\t%s\n' "${SKOGAI_SYSTEM_DIR}/commands"
    if [[ -n ${PATH:-} ]]; then
        IFS=: read -ra dirs <<<"$PATH"
        for dir in "${dirs[@]}"; do
            [[ -z $dir ]] || printf 'path\t%s\n' "$dir"
        done
    fi
    printf 'shipped\t%s\n' "${lib_dir%/*}/modules"
}

# Print `name<TAB>layer<TAB>path<TAB>dir<TAB>shadowed_by` for every discovered module.
# Supports single-file (<dir>/skogai-<name>) and folder (<dir>/<name>/{skogai-<name>,argc.sh})
# modules in commands/ and modules/ layers, and single-file skogai-<name> on PATH.
# With $1, only that layer is scanned.
skogai_modules() {
    local only="${1:-}" layer dir seen entry base name exe mod_dir by
    local i j fi_n fo_n
    local -a visited=() files=() subdirs=()
    local -a f_names=() f_paths=() f_dirs=()
    local -a d_names=() d_paths=() d_dirs=()
    local -A winner=()
    local LC_ALL=C
    local had_nullglob=0
    shopt -q nullglob && had_nullglob=1
    shopt -s nullglob

    _emit_module() {
        local m_name="$1" m_layer="$2" m_path="$3" m_dir="$4" m_by=""
        m_by="${winner[$m_name]:-}"
        [[ $SKOGAI_RESERVED != *" $m_name "* ]] || m_by="builtin"
        [[ -n $m_by ]] || winner[$m_name]="$m_path"
        printf '%s\t%s\t%s\t%s\t%s\n' "$m_name" "$m_layer" "$m_path" "$m_dir" "$m_by"
    }

    while IFS=$'\t' read -r layer dir; do
        [[ -z $only || $layer == "$only" ]] || continue
        [[ -d $dir ]] || continue
        for seen in "${visited[@]}"; do
            [[ $dir -ef $seen ]] && continue 2
        done
        visited+=("$dir")

        local clean_dir="${dir%/}"
        [[ -n $clean_dir ]] || clean_dir="/"

        f_names=() f_paths=() f_dirs=()
        d_names=() d_paths=() d_dirs=()

        # Single-file modules: <dir>/skogai-<name>
        files=("${clean_dir%/}"/skogai-*)
        for entry in "${files[@]}"; do
            name="${entry##*/skogai-}"
            [[ $name =~ ^[a-z][a-z0-9-]*$ && -f $entry && -x $entry ]] || continue
            if [[ $layer != path && -d "${clean_dir%/}/$name" ]]; then
                mod_dir="${clean_dir%/}/$name"
            else
                mod_dir="$clean_dir"
            fi
            f_names+=("$name")
            f_paths+=("$entry")
            f_dirs+=("$mod_dir")
        done

        # Folder modules (commands/ and modules/ dirs only, not PATH):
        # <dir>/<name>/skogai-<name> or <dir>/<name>/argc.sh (prefer skogai-<name>)
        if [[ $layer != path ]]; then
            subdirs=("${clean_dir%/}"/*)
            for entry in "${subdirs[@]}"; do
                [[ -d $entry ]] || continue
                base="${entry##*/}"
                [[ $base =~ ^[a-z][a-z0-9-]*$ ]] || continue
                exe=""
                if [[ -f "$entry/skogai-$base" && -x "$entry/skogai-$base" ]]; then
                    exe="$entry/skogai-$base"
                elif [[ -f "$entry/argc.sh" && -x "$entry/argc.sh" ]]; then
                    exe="$entry/argc.sh"
                else
                    continue
                fi
                d_names+=("$base")
                d_paths+=("$exe")
                d_dirs+=("$entry")
            done
        fi

        # Merge both sorted lists alphabetically by name (single-file before folder on tie).
        i=0 j=0 fi_n=${#f_names[@]} fo_n=${#d_names[@]}
        while ((i < fi_n || j < fo_n)); do
            if ((j >= fo_n)) || { ((i < fi_n)) && [[ ${f_names[i]} < ${d_names[j]} || ${f_names[i]} == "${d_names[j]}" ]]; }; then
                _emit_module "${f_names[i]}" "$layer" "${f_paths[i]}" "${f_dirs[i]}"
                ((++i))
            else
                _emit_module "${d_names[j]}" "$layer" "${d_paths[j]}" "${d_dirs[j]}"
                ((++j))
            fi
        done
    done < <(skogai_layers)

    unset -f _emit_module
    ((had_nullglob)) || shopt -u nullglob
    return 0
}

# Resolve active module $1 (optionally restricted to layer $2).
# Sets REPLY (executable path), REPLY_DIR (module dir), REPLY_LAYER.
skogai_module_path() {
    local target="${1:-}" only="${2:-}" name layer path dir by
    REPLY="" REPLY_DIR="" REPLY_LAYER=""
    [[ -n $target ]] || return 1
    while IFS=$'\t' read -r name layer path dir by; do
        if [[ $name == "$target" && -z $by ]]; then
            REPLY="$path"
            REPLY_DIR="$dir"
            REPLY_LAYER="$layer"
            return 0
        fi
    done < <(skogai_modules "$only")
    return 1
}

# Detect whether a file is an argc script (uses --argc-eval or skogai_exec).
skogai_is_argc() {
    [[ -f ${1:-} ]] || return 1
    LC_ALL=C grep -IqE -- '(--argc-eval|skogai_exec)' "$1" 2>/dev/null
}

# --- completion --------------------------------------------------------------

# skogai_complete argc|usage <script> <name> <word>...: what argc offers for the last word.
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
