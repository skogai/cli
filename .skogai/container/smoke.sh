#!/bin/sh
# Smoke test run inside the runtime image as an unprivileged user with a fresh HOME.
set -eu
fail() { echo "smoke: $*" >&2; exit 1; }
skogai --version | grep -Eq '^skogai [0-9]+\.[0-9]+\.[0-9]+' || fail "--version"
skogai usage | grep -Eq '^bin "?skogai"?' || fail "usage spec"
skogai env --json >/dev/null || fail "env --json"
skogai commands --json | grep -q '"name": "greet"' || fail "example extension not discovered"
[ "$(skogai greet agent)" = "greetings, agent" ] || fail "running example extension"
set +e; skogai doctor --json >/dev/null; rc=$?; set -e
[ "$rc" -le 3 ] || fail "doctor exit $rc"
set +e; skogai no-such-command >/dev/null 2>&1; rc=$?; set -e
[ "$rc" -ne 0 ] || fail "unknown command exited 0"
echo "smoke: ok ($(skogai --version))"
