#!/usr/bin/env bash
# One command from committed work to an updated machine: bump (CHANGELOG.md
# from the commit subjects when Unreleased is empty), commit "Release vX.Y.Z",
# push to master, follow ci/tag/release.yml, then `skogai update`.
#
# Usage: scripts/release.sh [patch|minor|major|X.Y.Z]   (default: patch)
set -euo pipefail
cd "$(dirname "$0")/.."
fail() { echo "release: $*" >&2; exit 1; }

[ -z "$(git status --porcelain)" ] || fail "working tree not clean; commit the change first (its subject becomes the CHANGELOG.md line)"
[ "$(git symbolic-ref --short HEAD)" = master ] || fail "releases go out from master"
git fetch --quiet origin master
[ -z "$(git rev-list HEAD..origin/master)" ] || fail "master is behind origin/master; pull first"

scripts/bump.sh "${1:-patch}"
new=$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name=="skogai") | .version')
git commit --quiet -am "Release v$new"
git push --quiet origin HEAD:master
scripts/release-watch.sh "$(git rev-parse HEAD)"
skogai_bin=$(command -v skogai)
case "$skogai_bin" in */target/*) skogai_bin="$HOME/.local/share/mise/shims/skogai" ;; esac
"$skogai_bin" update
