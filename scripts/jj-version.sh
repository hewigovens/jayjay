#!/usr/bin/env bash
set -euo pipefail

# The jj CLI behind test fixtures must match the jj-lib the app links, so its version comes from that pin.
version="$(sed -n 's/^jj-lib = { version = "\([^"]*\)".*/\1/p' "$(dirname "${BASH_SOURCE[0]}")/../Cargo.toml")"
[[ -n "$version" ]] || { echo "Missing jj-lib version in Cargo.toml" >&2; exit 1; }
echo "$version"
