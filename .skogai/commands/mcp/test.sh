#!/usr/bin/env bash
# skogai mcp over its real protocol, with one server process and a throwaway module that appears,
# changes, breaks and recovers while it runs. Needs skogai, argc, jq and usage on PATH.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
mkdir "$t/commands"
export SKOGAI_COMMANDS=$t/commands

toy() { # toy <extra kdl>
    cat >"$t/commands/skogai-toy" <<'S'
#!/usr/bin/env bash
# @meta check check
dir=$(dirname "$0")/..
case "$*" in
    check) [[ ! -e $dir/broken ]] || { echo "toy lost its server" >&2; exit 1; } ;;
    *) [[ ! -e $dir/broken ]] || exit 1; echo "ran: $*"; [[ ${1:-} != fail ]] || exit 1 ;;
esac
S
    chmod +x "$t/commands/skogai-toy"
    cat >"$t/commands/skogai-toy.usage.kdl" <<S
cmd toy help="Toy" effect=read {
  cmd check effect=read
  cmd fail effect=read
  cmd show effect=read { flag "--fix" effect=write; arg "[what]" }
  cmd labels effect=read { arg "[repo]"; arg "[args]..." var=#true; cmd delete effect=destructive { arg "<id>" } }
  cmd mystery
  $1
}
S
}

coproc server { "$here/../skogai-mcp" serve; }
n=0 fails=0
ask() { # ask <method> <params>
    n=$((n + 1))
    jq -cn --argjson n $n --arg m "$1" --argjson p "$2" '{jsonrpc: "2.0", id: $n, method: $m, params: $p}' >&"${server[1]}"
    IFS= read -r -t 60 answer <&"${server[0]}"
}
call() { # call <tool> <words…>
    ask tools/call "$(jq -cn --arg t "$1" '{name: $t, arguments: {words: $ARGS.positional}}' --args -- "${@:2}")"
}
want() { # want <what> <jq test on the answer>
    if jq -e "(.result.content[0].text // \"\") as \$text | $2" <<<"$answer" >/dev/null; then
        echo "ok   $1"
    else
        echo "FAIL $1: $answer"
        fails=$((fails + 1))
    fi
}

ask initialize '{"protocolVersion": "2025-06-18"}'
want "starts without the module" '.result.instructions | contains("toy") | not'
ask tools/list '{}'
want "lists five tools" '.result.tools | length == 5'
call read toy show
want "a missing module does not run" '.result.isError'
toy ''
call read toy show a
want "a new module works on the next call" '$text | contains("ran: show a")'
call read toy extra
want "an unknown word is refused" '.result.isError and ($text | contains("Not run"))'
toy 'cmd extra effect=read'
call read toy extra
want "a verb added now works now" '$text | contains("ran: extra")'
call complete toy ex
want "and completes" '$text | startswith("extra")'
call help toy
want "help is rendered" '$text | contains("extra")'
call read toy show --fix
want "a flag can raise the effect" '.result.isError and ($text | contains("effect of this line is write"))'
call run toy show --fix
want "run may write" '$text | contains("effect: write, exit: 0")'
call read toy labels cli delete 5
want "a verb hidden in loose arguments counts" '.result.isError and ($text | contains("is destructive"))'
call read toy mystery
want "no declared effect is not read" '.result.isError and ($text | contains("is unknown"))'
call read toy show 'a; echo $HOME'
want "words never reach a shell" '$text | contains("ran: show a; echo $HOME")'
call read toy fail
want "a failing call on a healthy command says so" '.result.isError and ($text | contains("still passes"))'
touch "$t/broken"
call read toy show
want "a command that breaks is withdrawn with the reason" '.result.isError and ($text | contains("toy lost its server"))'
call status
want "status lists it" '$text | contains("not working now: toy")'
rm "$t/broken"
call read toy show back
want "and is back once it is repaired" '$text | contains("ran: show back")'
sed '/@meta check/d' "$t/commands/skogai-toy" >"$t/commands/skogai-untagged"
chmod +x "$t/commands/skogai-untagged"
call read untagged show
want "a command without a check is not offered" '.result.isError and ($text | contains("not offered"))'
ask tools/call '{"name": "read", "arguments": {"words": "toy show"}}'
want "a bad call is a protocol error" '.error.code == -32602'
echo 'not json' >&"${server[1]}"
IFS= read -r -t 10 answer <&"${server[0]}"
want "broken input does not stop the server" '.error.code == -32700'
ask ping '{}'
want "still alive" '.result == {}'
exit $((fails > 0))
