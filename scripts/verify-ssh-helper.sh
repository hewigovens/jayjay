#!/usr/bin/env bash
# Checks that a built SSH helper starts and greets; macOS binds every library symbol at launch, so this also proves the cross-link. Intel helpers need Rosetta.
set -euo pipefail

target="${1:?usage: verify-ssh-helper.sh <target> <helper>}"
helper="${2:?usage: verify-ssh-helper.sh <target> <helper>}"
run=()

if [[ "$target" == *-apple-darwin ]]; then
  arch="${target%%-*}"
  run=(arch "-${arch/aarch64/arm64}")
  expected="$(rustc --print deployment-target --target "$target")"
  minimum="$(vtool -show-build "$helper" | awk '$1 == "minos" || $1 == "version" { print $2; exit }')"
  [[ "$minimum" == "${expected#*=}" ]] || { echo "The $target helper requires macOS $minimum instead of ${expected#*=}." >&2; exit 1; }
fi

hello="$(${run[@]+"${run[@]}"} "$helper" < /dev/null)" || { echo "The $target helper does not start." >&2; exit 1; }
[[ "$hello" == '{"protocol":'* ]] || { echo "The $target helper answered: $hello" >&2; exit 1; }
echo "The $target helper starts"
