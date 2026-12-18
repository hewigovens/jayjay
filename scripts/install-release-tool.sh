#!/usr/bin/env bash
set -euo pipefail

if (( $# != 4 )); then
  echo "Usage: $0 <url> <archive-member> <destination> <--pinned|sha256>" >&2
  exit 2
fi

url=$1
member=$2
destination=$3
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

expected=$4
if [[ "$expected" == --pinned ]]; then
  pins="$(dirname "${BASH_SOURCE[0]}")/release-tools.sha256"
  expected=$(awk -v asset="${url##*/}" '{ sub(/\r$/, "") } $2 == asset { print $1 }' "$pins")
fi
if [[ ! "$expected" =~ ^[[:xdigit:]]{64}$ ]]; then
  echo "Missing or invalid SHA-256 for $url" >&2
  exit 1
fi

curl -fsSL --retry 5 --retry-connrefused "$url" -o "$tmp/archive"
if command -v sha256sum >/dev/null; then
  actual=$(sha256sum < "$tmp/archive")
else
  actual=$(shasum -a 256 < "$tmp/archive")
fi
actual=${actual%% *}
if [[ "$actual" != "$(printf '%s' "$expected" | tr A-F a-f)" ]]; then
  echo "SHA-256 mismatch for $url: expected $expected, got $actual" >&2
  exit 1
fi

# Git Bash lacks unzip. Windows ships bsdtar, which also reads ZIP archives.
tar=tar
if [[ "${RUNNER_OS:-}" == Windows || "${OS:-}" == Windows_NT ]]; then
  tar="$(cygpath -S)/tar.exe"
fi
"$tar" -xOf "$tmp/archive" -- "$member" > "$tmp/tool"
mkdir -p "$(dirname "$destination")"
chmod 755 "$tmp/tool"
mv -f "$tmp/tool" "$destination"
