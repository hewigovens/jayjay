#!/usr/bin/env bash
# Prints a directory of DirectX shader objects for the pinned gpui. Only Windows can compile them, so the first call per gpui version does it over SSH on JAYJAY_WINDOWS_HOST.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
host="${JAYJAY_WINDOWS_HOST:-win11}"
manifest="$(cargo metadata --locked --format-version 1 --manifest-path "$root/Cargo.toml" | grep -o '[^"]*/gpui_renderer_d3d11[^"/]*/Cargo.toml' | sort -u)"
source="$(dirname "$manifest")/src/shaders.hlsl"
compiler="$root/scripts/windows/compile-shaders.ps1"
cache="$root/target/gpui-shaders/$(cat "$source" "$compiler" | shasum -a 256 | cut -c1-16)"

if [[ ! -d "$cache" ]]; then
  staging="$(mktemp -d)"
  trap 'rm -rf "$staging"' EXIT
  remote="jayjay-shaders-$(basename "$staging")"
  ssh "$host" "mkdir $remote" >&2
  trap 'rm -rf "$staging"; ssh "$host" "rmdir /s /q $remote" >&2' EXIT
  scp -q "$source" "$compiler" "$host:$remote/" >&2
  ssh "$host" "powershell -ExecutionPolicy Bypass -File $remote\\compile-shaders.ps1" >&2
  scp -q "$host:$remote/cso/*.cso" "$staging/" >&2
  mkdir -p "$(dirname "$cache")"
  mv "$staging" "$cache"
fi
echo "$cache"
