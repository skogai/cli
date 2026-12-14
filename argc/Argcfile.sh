#!/usr/bin/env bash
# @describe Tasks of the argc edition: `argc <task>` in this directory, every argument completed
# @meta version 0.5.1
# @meta require-tools argc,jq
# @meta dotenv .env
# @meta combine-shorts
# @env SKOGAI_RUST  Rust build to compare with (default: the newest debug build)

# shellcheck disable=SC2154 # argc_* are assigned by --argc-eval
set -o pipefail

# @cmd Lint, every suite and the comparison, side by side
# @meta default-subcommand
# @meta effect read
check() {
    argc --argc-parallel "$PWD/Argcfile.sh" lint ::: test ::: compare --check
}

# @cmd Run the bats suites
# @alias t
# @meta require-tools bats
# @meta effect read
# @option -f --filter[?`_choice_test`] <NAME>   Only tests whose name matches
# @arg suite*[`_choice_suite`]                  Which suites (default: all)
test() {
    local args=() suite
    [[ -z ${argc_filter:-} ]] || args+=(--filter "$argc_filter")
    for suite in "${argc_suite[@]}"; do args+=("tests/$suite.bats"); done
    [[ ${#argc_suite[@]} -gt 0 ]] || args+=(tests)
    bats "${args[@]}"
}

# @cmd shellcheck, shfmt and `skogai module check`
# @meta require-tools shellcheck,shfmt
# @flag --fix   Let shfmt rewrite the files
lint() {
    local files status=0 mode=-d
    [[ -z ${argc_fix:-} ]] || mode=-w
    mapfile -t files < <(_scripts)
    shellcheck -x -P SCRIPTDIR -S warning "${files[@]}" || status=1
    shfmt -i 4 "$mode" "${files[@]}" || status=1
    SKOGAI_COMMANDS="$PWD/modules" bin/skogai module check config module --strict || status=1
    return "$status"
}

# @cmd Compare what argc and usage complete and reject for the same CLI
# @meta require-tools usage
# @arg args~[?`_choice_compare`]   Passed to compare/run
compare() {
    compare/run "${argc_args[@]}"
}

# @cmd Time one TAB, engine and script included
# @meta effect read
# @option -n --runs[`_valid_runs`]   How many times (default: 20)
# @arg words~                        The command line, e.g. `log show c0`
bench() {
    local i start times=()
    for ((i = 0; i < ${argc_runs:-20}; i++)); do
        start="${EPOCHREALTIME/[.,]/}"
        argc --argc-compgen fish "$PWD/bin/skogai" skogai "${argc_words[@]:-}" >/dev/null
        times+=("$((${EPOCHREALTIME/[.,]/} - start))")
    done
    printf '%s\n' "${times[@]}" | sort -n |
        awk '{ t[NR] = $1 } END { printf "median %.1f ms, slowest %.1f ms\n", t[int((NR + 1) / 2)] / 1000, t[NR] / 1000 }'
}

# @cmd Run the CLI from this checkout
# @arg args~[?`_choice_skogai`]   A skogai command line
skogai() {
    bin/skogai "${argc_args[@]}"
}

# @cmd Open a shell with this skogai first on PATH and TAB wired up; nothing is installed
# @arg shell[=bash|zsh|fish]
shell() {
    local rc="${XDG_CACHE_HOME:-$HOME/.cache}/skogai/argc/shell" bin
    bin="$(printf %q "$PWD/bin")"
    mkdir -p "$rc" || return 4
    # mise binds its completion for the installed skogai at the first prompt, after the startup
    # file, so bash and zsh bind this one again after that.
    case "$argc_shell" in
    bash)
        printf '%s\n' '[[ -r ~/.bashrc ]] && . ~/.bashrc' "PATH=$bin:\$PATH" \
            'source <(argc --argc-completions bash skogai)' \
            'PROMPT_COMMAND+=("complete -F _argc_completer -o nospace -o nosort skogai")' >"$rc/bashrc"
        command bash --rcfile "$rc/bashrc" -i
        ;;
    zsh)
        # shellcheck disable=SC2016 # for zsh to expand
        local hook='_skogai_argc() { compdef _argc_completer skogai; }; precmd_functions+=(_skogai_argc)'
        printf '%s\n' '[[ -r ~/.zshrc ]] && . ~/.zshrc' "path=($bin \$path)" \
            '(($+functions[compdef])) || { autoload -Uz compinit && compinit -D; }' \
            'source <(argc --argc-completions zsh skogai)' "$hook" >"$rc/.zshrc"
        ZDOTDIR="$rc" command zsh -i
        ;;
    fish)
        command fish -i -C "set -p PATH $bin; argc --argc-completions fish skogai | source"
        ;;
    esac
}

# Runs around choice functions too, so paths below are the same at TAB time.
_argc_before() { cd "$(dirname "$(realpath "$0")")" || exit; }

_scripts() {
    printf '%s\n' Argcfile.sh bin/skogai core/skogai lib/*.sh modules/skogai-* compare/run compare/tour tests/*.bash tests/*.bats
}
_choice_suite() {
    local file
    for file in tests/*.bats; do basename "$file" .bats; done
}
_choice_test() { sed -n 's/^@test "\(.*\)" {$/\1/p' tests/*.bats; }
_choice_compare() { _delegate "$PWD/compare/run"; }
_choice_skogai() { _delegate "$PWD/bin/skogai"; }
# Complete the rest of the line as if it had been typed after another argc script.
_delegate() {
    local words=("${argc__args[@]:2}")
    ((${#words[@]})) || words=("")
    words[-1]="$ARGC_LAST_ARG"
    argc --argc-compgen generic "$1" "" "${words[@]}"
}
# The range is the validator; at TAB time the same function suggests values.
_valid_runs() {
    if [[ -n ${ARGC_COMPGEN:-} ]]; then
        printf '5\n20\n100\n'
    elif [[ $argc_runs =~ ^[1-9][0-9]{0,3}$ ]]; then
        echo "$argc_runs"
    else
        echo '1 to 9999'
    fi
}

eval "$(argc --argc-eval "$0" "$@")"
