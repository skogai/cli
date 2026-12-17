#!/usr/bin/env bash
# Bump the version in the working tree, as part of the change being committed:
# Cargo.toml, Cargo.lock, and CHANGELOG.md's `## [Unreleased]` entries under
# `## [X.Y.Z] - date` with their compare link. It commits, tags and pushes
# nothing: once `ci` passes on master, tag-release.yml tags the new version and
# releases it (DECISIONS.md "Releases are tagged by CI, not by hand").
#
# Usage: scripts/bump.sh [patch|minor|major|X.Y.Z]   (default: patch)
set -euo pipefail
cd "$(dirname "$0")/.."

level="${1:-patch}"
fail() { echo "bump: $*" >&2; exit 1; }

cur=$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name=="skogai") | .version')
IFS=. read -r ma mi pa <<<"$cur"
case "$level" in
  patch) new="$ma.$mi.$((pa+1))" ;;
  minor) new="$ma.$((mi+1)).0" ;;
  major) new="$((ma+1)).0.0" ;;
  [0-9]*.[0-9]*.[0-9]*) new="$level" ;;
  *) echo "bump: level must be patch|minor|major|X.Y.Z, got '$level'" >&2; exit 2 ;;
esac

git fetch --quiet --tags origin 2>/dev/null || echo "bump: could not fetch tags; checking local tags only" >&2
git rev-parse -q --verify "refs/tags/v$new" >/dev/null && fail "tag v$new already exists; pick the next version"
grep -q '^## \[Unreleased\]$' CHANGELOG.md || fail "CHANGELOG.md has no '## [Unreleased]' section"
grep -q "^\[Unreleased\]: .*/compare/v$cur\.\.\.HEAD$" CHANGELOG.md ||
  fail "CHANGELOG.md needs '[Unreleased]: .../compare/v$cur...HEAD'"
entries=$(sed -n '/^## \[Unreleased\]$/,/^## \[/{/^## \[/d;/^[[:space:]]*$/d;p}' CHANGELOG.md)
[ -n "$entries" ] || fail "'## [Unreleased]' in CHANGELOG.md is empty; describe the change there first"

sed -i "0,/^version = \"$cur\"/s//version = \"$new\"/" Cargo.toml
cargo update --workspace --quiet
got=$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name=="skogai") | .version')
[ "$got" = "$new" ] || fail "Cargo.toml says $got, expected $new"
sed -i "s/^## \[Unreleased\]$/## [Unreleased]\n\n## [$new] - $(date +%F)/" CHANGELOG.md
sed -i "s|^\[Unreleased\]: \(.*\)/compare/v$cur\.\.\.HEAD$|[Unreleased]: \1/compare/v$new...HEAD\n[$new]: \1/compare/v$cur...v$new|" CHANGELOG.md
scripts/check-version.sh

echo "bump: $cur -> $new in Cargo.toml, Cargo.lock and CHANGELOG.md. Commit it with the change and push to master; then 'mise run release:watch' follows ci, the tag and the release." >&2
