#!/usr/bin/env bash
# Compare the CLI this checkout builds with a released one, and fail on a breaking change
# that the version does not announce: below 1.0 that takes a minor bump, after it a major.
#
# Usage: scripts/spec-diff.sh [vX.Y.Z]   (default: the latest release)
# Needs: cargo, curl, usage. Reads only the released skogai.usage.kdl.
set -euo pipefail
cd "$(dirname "$0")/.."

base="https://github.com/skogai/cli/releases"
if [ $# -gt 0 ]; then url="$base/download/$1"; else url="$base/latest/download"; fi
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl -fsSL "$url/skogai.usage.kdl" -o "$work/released.usage.kdl"
cargo run --quiet --locked -- usage >"$work/current.usage.kdl"

version() { sed -n 's/^version "\{0,1\}\([0-9.]*\)"\{0,1\}$/\1/p' "$1"; }
series() { awk -F. '{ print ($1 == 0) ? $1 "." $2 : $1 }' <<<"$1"; }
old="$(version "$work/released.usage.kdl")"
new="$(version "$work/current.usage.kdl")"
[ -n "$old" ] && [ -n "$new" ] || { echo "spec-diff: no version in a spec" >&2; exit 1; }

echo "skogai $old -> $new" >&2
if usage diff "$work/released.usage.kdl" "$work/current.usage.kdl"; then exit 0; fi
if [ "$(series "$old")" != "$(series "$new")" ]; then
  echo "spec-diff: breaking, and $new announces it" >&2
  exit 0
fi
echo "spec-diff: breaking change from $old needs more than $new" >&2
exit 1
