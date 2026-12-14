#!/bin/sh
# Offline test for scripts/install.sh: builds a fake release (archive, packslip
# manifest, man page, skill) in a temp dir, serves it through file:// URLs, and
# checks a fresh install, a same-version rerun, --claude, and that a checksum
# mismatch fails without touching the installed binary.
# Needs: sh, curl, tar, base64, sha256sum or shasum.
set -eu

script="$(cd "$(dirname "$0")" && pwd)/install.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM
fail() { echo "test-install: FAIL: $*" >&2; exit 1; }
sha() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }

case "$(uname -s)/$(uname -m)" in
  Linux/x86_64|Linux/amd64) asset="skogai-x86_64-unknown-linux-gnu.tar.gz" ;;
  Linux/aarch64|Linux/arm64) asset="skogai-aarch64-unknown-linux-gnu.tar.gz" ;;
  Darwin/*) asset="skogai-universal-apple-darwin.tar.gz" ;;
  *) echo "test-install: skipped on $(uname -s)/$(uname -m)" >&2; exit 0 ;;
esac

# release VERSION [BAD]: a fake release whose binary reports VERSION. With BAD,
# the manifest's sha256 for the archive is wrong.
release() {
  dir="$work/mirror/download/v$1"
  mkdir -p "$dir" "$work/build" "$work/mirror/raw/v$1/skills/skogai"
  printf '#!/bin/sh\n[ "${1:-}" = --version ] && echo "skogai %s"\nexit 0\n' "$1" >"$work/build/skogai"
  chmod 755 "$work/build/skogai"
  mkdir -p "$work/build/plugins/demo"
  echo "$1" >"$work/build/plugins/demo/version"
  [ "$1" = 1.0.0 ] && echo old >"$work/build/plugins/demo/removed-later" || rm -f "$work/build/plugins/demo/removed-later"
  tar -czf "$dir/$asset" -C "$work/build" skogai plugins
  digest="$(sha "$dir/$asset")"
  [ "${2:-}" = bad ] && digest="0000000000000000000000000000000000000000000000000000000000000000"
  statement="{\"_type\":\"https://in-toto.io/Statement/v1\",\"subject\":[{\"name\":\"other.tar.gz\",\"digest\":{\"sha256\":\"1111\"}},{\"name\":\"$asset\",\"digest\":{\"sha256\":\"$digest\",\"sha512\":\"22\"}}]}"
  payload="$(printf '%s' "$statement" | base64 | tr -d '\n')"
  printf '{"mediaType":"application/vnd.dev.sigstore.bundle.v0.3+json","dsseEnvelope":{"payload":"%s","payloadType":"application/vnd.in-toto+json"}}\n' "$payload" >"$dir/packslip.sigstore.json"
  echo ".TH SKOGAI 1" >"$dir/skogai.1"
  echo "skill $1" >"$work/mirror/raw/v$1/skills/skogai/SKILL.md"
}

export SKOGAI_INSTALL_DOWNLOAD_URL="file://$work/mirror/download"
export SKOGAI_INSTALL_RAW_URL="file://$work/mirror/raw"
export HOME="$work/home"
prefix="$work/prefix"
run() { sh "$script" --prefix "$prefix" "$@" 2>"$work/log"; }

release 1.0.0
run --version 1.0.0 || { cat "$work/log" >&2; fail "fresh install"; }
[ "$("$prefix/bin/skogai" --version)" = "skogai 1.0.0" ] || fail "installed binary reports the wrong version"
[ -f "$prefix/share/man/man1/skogai.1" ] || fail "man page not installed"
[ "$(cat "$prefix/share/skogai/plugins/demo/version")" = 1.0.0 ] || fail "plugins not installed"
ls -a "$prefix/bin" | grep -q '^\.skogai\.' && fail "temp file left in bin dir"

run --version 1.0.0 || fail "same-version rerun"
grep -q "already installed" "$work/log" || fail "same-version rerun reinstalled"

run --version 1.0.0 --claude || { cat "$work/log" >&2; fail "--claude"; }
[ "$(cat "$HOME/.claude/skills/skogai/SKILL.md")" = "skill 1.0.0" ] || fail "--claude did not install the skill"

release 2.0.0 bad
if run --version 2.0.0; then fail "checksum mismatch was accepted"; fi
grep -q "sha256 mismatch" "$work/log" || fail "mismatch not reported: $(cat "$work/log")"
[ "$("$prefix/bin/skogai" --version)" = "skogai 1.0.0" ] || fail "checksum mismatch replaced the installed binary"

release 3.0.0
run --version 3.0.0 || fail "update"
[ "$("$prefix/bin/skogai" --version)" = "skogai 3.0.0" ] || fail "update did not replace the binary"
[ "$(cat "$prefix/share/skogai/plugins/demo/version")" = 3.0.0 ] || fail "update did not replace the plugins"
[ ! -e "$prefix/share/skogai/plugins/demo/removed-later" ] || fail "update kept a file the new plugins do not have"

set +e; sh "$script" --bogus 2>/dev/null; rc=$?; set -e
[ "$rc" = 2 ] || fail "unknown option exited $rc, expected 2"

echo "test-install: ok" >&2
