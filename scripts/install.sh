#!/bin/sh
# Install or update skogai from a GitHub release, for machines without mise
# (Claude Code cloud containers, CI, throwaway boxes). On a hub, mise's
# `packslip:` backend installs skogai and verifies its Sigstore signature; use
# that instead.
#
#   curl -fsSL https://raw.githubusercontent.com/skogai/cli/master/scripts/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/skogai/cli/master/scripts/install.sh | sh -s -- --claude
#
# Options:
#   --version X.Y.Z   install this release instead of the latest
#   --prefix DIR      install DIR/bin/skogai, DIR/share/man/man1/skogai.1 and the
#                     Claude Code plugins in DIR/share/skogai/plugins
#                     (default: /usr/local when writable, else ~/.local)
#   --claude          also install the version-matched agent skill into
#                     ${CLAUDE_CONFIG_DIR:-~/.claude}/skills/skogai and print
#                     `skogai doctor` to stderr; for a cloud environment's
#                     setup script
#   --force           reinstall even if this version is already installed
#
# Re-running it is the update: it does nothing when the installed version is
# already the requested one.
#
# The archive's sha256 is checked against the release's signed packslip
# manifest (packslip.sigstore.json). The signature itself is not verified here:
# that needs cosign or mise. Needs: curl, tar, sha256sum or shasum, base64.
#
# SKOGAI_INSTALL_DOWNLOAD_URL and SKOGAI_INSTALL_RAW_URL replace the GitHub
# release-download and raw-file bases; scripts/test-install.sh points them at
# a local file:// mirror.
set -eu

repo="skogai/cli"
download_url="${SKOGAI_INSTALL_DOWNLOAD_URL:-https://github.com/$repo/releases/download}"
raw_url="${SKOGAI_INSTALL_RAW_URL:-https://raw.githubusercontent.com/$repo}"
version=""
prefix="${SKOGAI_INSTALL_PREFIX:-}"
claude=false
force=false

say() { echo "skogai-install: $*" >&2; }
die() { say "error: $*"; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --version) [ $# -ge 2 ] || die "--version needs a value"; version="${2#v}"; shift 2 ;;
    --version=*) version="${1#--version=}"; version="${version#v}"; shift ;;
    --prefix) [ $# -ge 2 ] || die "--prefix needs a value"; prefix="$2"; shift 2 ;;
    --prefix=*) prefix="${1#--prefix=}"; shift ;;
    --claude) claude=true; shift ;;
    --force) force=true; shift ;;
    -h|--help) echo "usage: install.sh [--version X.Y.Z] [--prefix DIR] [--claude] [--force]"; exit 0 ;;
    *) echo "skogai-install: unknown option: $1 (see --help)" >&2; exit 2 ;;
  esac
done

for tool in curl tar base64; do
  command -v "$tool" >/dev/null 2>&1 || die "$tool is required"
done
if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
  die "sha256sum or shasum is required"
fi

case "$(uname -s)/$(uname -m)" in
  Linux/x86_64|Linux/amd64) asset="skogai-x86_64-unknown-linux-gnu.tar.gz" ;;
  Linux/aarch64|Linux/arm64) asset="skogai-aarch64-unknown-linux-gnu.tar.gz" ;;
  Darwin/*) asset="skogai-universal-apple-darwin.tar.gz" ;;
  *) die "no release build for $(uname -s)/$(uname -m); build from source with cargo" ;;
esac

if [ -z "$version" ]; then
  # The /releases/latest page redirects to /releases/tag/vX.Y.Z; no API call, so no rate limit.
  latest="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest")" \
    || die "could not reach github.com to find the latest release"
  version="${latest##*/v}"
fi
case "$version" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *) die "not a release version: '$version'" ;;
esac
tag="v$version"

if [ -z "$prefix" ]; then
  if [ -w /usr/local/bin ] || { [ ! -e /usr/local/bin ] && [ -w /usr/local ]; }; then
    prefix=/usr/local
  else
    prefix="$HOME/.local"
  fi
fi
bin_dir="$prefix/bin"
man_dir="$prefix/share/man/man1"
plugins_dir="$prefix/share/skogai/plugins"

installed=""
if [ -x "$bin_dir/skogai" ]; then
  installed="$("$bin_dir/skogai" --version 2>/dev/null | sed -n 's/^skogai //p')" || installed=""
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM
base="$download_url/$tag"

if [ "$installed" = "$version" ] && [ "$force" = false ]; then
  say "skogai $version is already installed at $bin_dir/skogai"
else
  say "installing skogai $version ($asset) into $prefix"
  curl -fsSL -o "$work/$asset" "$base/$asset" || die "download failed: $base/$asset"
  curl -fsSL -o "$work/manifest.json" "$base/packslip.sigstore.json" \
    || die "download failed: $base/packslip.sigstore.json"

  # The DSSE payload is a compact in-toto statement listing each asset's sha256.
  payload="$(tr -d '\n' <"$work/manifest.json" | sed -n 's/.*"payload" *: *"\([^"]*\)".*/\1/p')"
  [ -n "$payload" ] || die "packslip manifest has no payload"
  statement="$(printf '%s' "$payload" | base64 -d 2>/dev/null || printf '%s' "$payload" | base64 -D)"
  want="$(printf '%s' "$statement" | tr -d ' \n' \
    | sed -n "s/.*{\"name\":\"$asset\",\"digest\":{[^}]*\"sha256\":\"\([0-9a-f]*\)\".*/\1/p")"
  [ -n "$want" ] || die "packslip manifest lists no sha256 for $asset"
  got="$(sha256 "$work/$asset")"
  [ "$got" = "$want" ] || die "sha256 mismatch for $asset: got $got, manifest says $want"

  tar -xzf "$work/$asset" -C "$work"
  [ -f "$work/skogai" ] || die "$asset has no skogai binary"
  mkdir -p "$bin_dir"
  # Copy to a per-run temp file in the same dir, then rename: a running skogai
  # is never overwritten in place, and overlapping installs never share a file.
  new="$(mktemp "$bin_dir/.skogai.XXXXXX")"
  cp "$work/skogai" "$new" && chmod 755 "$new" && mv -f "$new" "$bin_dir/skogai" \
    || { rm -f "$new"; die "could not install into $bin_dir"; }

  # Where `skogai plugin path` looks. Releases before 0.6.0 have no plugins.
  if [ -d "$work/plugins" ]; then
    { mkdir -p "$(dirname "$plugins_dir")" && rm -rf "$plugins_dir" && cp -R "$work/plugins" "$plugins_dir"; } \
      || say "warning: could not install the Claude Code plugins into $plugins_dir"
  fi

  if curl -fsSL -o "$work/skogai.1" "$base/skogai.1"; then
    mkdir -p "$man_dir" && cp "$work/skogai.1" "$man_dir/skogai.1" \
      || say "warning: could not install the man page into $man_dir"
  else
    say "warning: $tag has no skogai.1 man page"
  fi
  say "installed $("$bin_dir/skogai" --version)"
fi

case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) say "note: $bin_dir is not on PATH; add it with: export PATH=\"$bin_dir:\$PATH\" (and put that line in ~/.profile to keep it)" ;;
esac

if [ "$claude" = true ]; then
  skill_dir="${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills/skogai"
  skill_url="$raw_url/$tag/skills/skogai/SKILL.md"
  if curl -fsSL -o "$work/SKILL.md" "$skill_url"; then
    mkdir -p "$skill_dir"
    cp "$work/SKILL.md" "$skill_dir/SKILL.md"
    say "installed the skogai skill ($tag) into $skill_dir"
  else
    say "warning: could not fetch the skogai skill from $skill_url"
  fi
  # A report for the setup log only: a container is not a hub, so warnings are expected.
  say "skogai doctor:"
  "$bin_dir/skogai" doctor >&2 || say "warning: skogai doctor exited $?"
fi
