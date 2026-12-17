#!/bin/sh
# The Cargo.toml version must equal the newest `## [X.Y.Z] - date` heading in
# CHANGELOG.md. A hand bump that leaves its entries under `## [Unreleased]`
# fails here instead of in tag-release.yml after the push. `mise run bump` keeps
# both in step.
set -eu
cd "$(dirname "$0")/.."
cargo=$(awk -F'"' '/^\[package\]/{p=1; next} /^\[/{p=0} p && /^version[[:space:]]*=/{print $2; exit}' Cargo.toml)
log=$(sed -n 's/^## \[\([0-9][0-9.]*[0-9]\)\] - .*/\1/p' CHANGELOG.md | head -n 1)
if [ "$cargo" != "$log" ]; then
  echo "check-version: Cargo.toml is $cargo but the newest CHANGELOG.md section is $log." >&2
  echo "check-version: move the Unreleased entries under '## [$cargo] - $(date +%F)' and add its compare link, or use 'mise run bump'." >&2
  exit 1
fi
echo "check-version: $cargo" >&2
