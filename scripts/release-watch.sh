#!/usr/bin/env bash
# Follow a commit pushed to master through to a published release: the `ci` run
# on it, the vX.Y.Z tag tag-release.yml makes, release.yml on that tag, and then
# scripts/smoke-release.sh. Exits non-zero at the first step that fails, so a
# broken master is seen at once instead of days later.
#
# Usage: scripts/release-watch.sh [commit]   (default: HEAD, which must be pushed)
# Needs: gh (authenticated), git.
set -euo pipefail
cd "$(dirname "$0")/.."

sha=$(git rev-parse "${1:-HEAD}")
short=${sha:0:7}
fail() { echo "release-watch: $*" >&2; exit 1; }
say() { echo "release-watch: $*" >&2; }

git fetch --quiet origin master
git merge-base --is-ancestor "$sha" origin/master || fail "$short is not on origin/master; push it first"
version=$(git show "$sha:Cargo.toml" | awk -F'"' '/^\[package\]/{p=1; next} /^\[/{p=0} p && /^version[[:space:]]*=/{print $2; exit}')
tag="v$version"

# Wait up to $1 seconds for "$2 ..." to print something.
poll() {
  local limit=$1; shift
  local out
  for _ in $(seq 1 $((limit / 5))); do
    out=$("$@" 2>/dev/null || true)
    [ -n "$out" ] && { echo "$out"; return 0; }
    sleep 5
  done
  return 1
}
run_id() { gh run list --workflow "$1" "${@:2}" --limit 1 --json databaseId --jq '.[0].databaseId // empty'; }
remote_tag_sha() { git ls-remote --tags origin "refs/tags/$tag^{}" | cut -f1; }

say "waiting for ci on $short"
id=$(poll 180 run_id ci.yml --commit "$sha") || fail "no ci run for $short after 3 min"
gh run watch "$id" --exit-status --interval 10 >/dev/null || fail "ci failed on $short: gh run view $id --log-failed"
say "ci passed"

tagged=$(remote_tag_sha)
if [ -n "$tagged" ] && [ "$tagged" != "$sha" ]; then
  say "$tag already tags ${tagged:0:7}; $short bumps no version, so it is not a release"
  exit 0
fi
say "waiting for tag-release to tag $tag"
tagged=$(poll 300 remote_tag_sha) || fail "$tag was not tagged after 5 min: gh run list --workflow tag-release.yml"
[ "$tagged" = "$sha" ] || fail "$tag tags ${tagged:0:7}, not $short"

say "waiting for release.yml on $tag"
id=$(poll 180 run_id release.yml --branch "$tag") || fail "no release.yml run for $tag after 3 min"
gh run watch "$id" --exit-status --interval 15 >/dev/null || fail "release.yml failed for $tag: gh run view $id --log-failed"
say "released $tag; smoke-testing it"
scripts/smoke-release.sh "$tag"
# mise caches remote versions for an hour, so right after a release it needs the cache off.
say "$tag is out. Update the hub: cd \"\$SKOGAI\" && MISE_FETCH_REMOTE_VERSIONS_CACHE=0 mise up packslip:github.com/skogai/cli"
