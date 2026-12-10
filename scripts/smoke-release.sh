#!/usr/bin/env bash
# Smoke-test a published release in a throwaway directory: download the Linux
# x86_64 binary and the usage spec through the GitHub REST API, then check that
# the binary reports the tag's version and that the read-only built-ins work.
#
# Usage: scripts/smoke-release.sh [vX.Y.Z]   (default: the latest release)
# Needs: gh (authenticated), jq, tar. Does not verify the Sigstore signature;
# `mise install packslip:github.com/skogai/cli@X.Y.Z` does that.
set -euo pipefail

repo="skogai/cli"
tag="${1:-$(gh api "repos/$repo/releases/latest" --jq .tag_name)}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "smoke: FAIL: $*" >&2; exit 1; }

release="$(gh api "repos/$repo/releases/tags/$tag")" || fail "no release $tag"
[ "$(jq -r .draft <<<"$release")" = "false" ] || fail "$tag is still a draft"
asset_id() { jq -r --arg n "$1" '.assets[] | select(.name == $n) | .id' <<<"$release"; }
fetch() {
  local id; id="$(asset_id "$1")"; [ -n "$id" ] || fail "$tag has no asset $1"
  gh api -H 'Accept: application/octet-stream' "repos/$repo/releases/assets/$id" >"$work/$1"
}
for a in skogai-x86_64-unknown-linux-gnu.tar.gz skogai.usage.kdl skogai.1 packslip.sigstore.json; do
  fetch "$a"
done
tar -xzf "$work/skogai-x86_64-unknown-linux-gnu.tar.gz" -C "$work"
bin="$(find "$work" -type f -name skogai -perm -u+x | head -1)"
[ -n "$bin" ] || fail "archive has no skogai binary"

# Run with an isolated home and hub so nothing on this machine leaks in.
# Run from the hub dir so the caller's checkout (and its .skogai/) is never found.
export HOME="$work/home" SKOGAI="$work/hub"
export XDG_CONFIG_HOME="$HOME/.config" XDG_STATE_HOME="$HOME/.local/state"
mkdir -p "$HOME" "$SKOGAI/.skogai"
unset SKOGAI_LOCAL_DIR SKOGAI_CONFIG_DIR SKOGAI_STATE_DIR SKOGAI_SYSTEM_DIR SKOGAI_COMMANDS SKOGAI_LOG SKOGAI_JSON
cd "$SKOGAI"

got="$("$bin" --version)"
[ "$got" = "skogai ${tag#v}" ] || fail "--version says '$got', expected 'skogai ${tag#v}'"
"$bin" usage >"$work/actual.usage.kdl" || fail "usage failed"
grep -q '^name' "$work/actual.usage.kdl" || fail "usage printed no spec"
diff "$work/actual.usage.kdl" "$work/skogai.usage.kdl" >/dev/null || fail "usage differs from the released skogai.usage.kdl"
"$bin" --json env | jq -e . >/dev/null || fail "env --json is not JSON"
"$bin" --json commands | jq -e . >/dev/null || fail "commands --json is not JSON"
"$bin" --json doctor | jq -e '.checks | length > 0' >/dev/null || fail "doctor --json has no checks"
set +e; "$bin" no-such-command >/dev/null 2>&1; code=$?; set -e
[ "$code" = 2 ] || fail "unknown command exited $code, expected 2"

echo "smoke: $tag ok ($got)"
