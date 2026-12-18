#!/usr/bin/env bash
set -euo pipefail

# jj-lib leaves the default revset aliases to jj-cli, so core's copy has to be compared with the release behind the jj-lib pin.
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
version="$(bash "$root/scripts/jj-version.sh")"
upstream="$(curl -fsSL --retry 3 "https://raw.githubusercontent.com/jj-vcs/jj/v$version/cli/src/config/revsets.toml")"

diff -u -L "jj-cli $version revsets.toml" -L "bundled revset_aliases.toml" \
  <(awk '/^\[revset-aliases\]$/ { found = 1 } found' <<<"$upstream") \
  <(sed 1d "$root/crates/jayjay-core/src/repo/config/revset_aliases.toml") \
  || { echo "The bundled revset aliases differ from jj-cli $version; see agents/dependencies.md#bumping-jj-lib." >&2; exit 1; }
