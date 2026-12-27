#!/usr/bin/env bash
# Packs the macOS build products and host tools for CI UI test shards: host-tools.tar (git, jj, replayd.plist for the Linux guest) and payload.tar (built app, UI test runner, xctestrun, fixtures, XCTest frameworks).
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

out="${1:?usage: pack-linux-ui.sh <out-dir>}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
dev="$(xcode-select -p)"
products="${derived_data#"$root"/}/Build/Products"
xctest="$dev/Platforms/MacOSX.platform/Developer"
jj_bin="$(command -v jj)"

# Preserve relative ../../bin/git symlinks inside git-core while placing git under CommandLineTools.
tar -cf "$out/host-tools.tar" -C "$dev" -s ',^,Library/Developer/CommandLineTools/,S' \
  usr/bin/git usr/libexec/git-core usr/share/git-core
tar -rhf "$out/host-tools.tar" -s ',^,usr/local/bin/,' -C "$(dirname "$jj_bin")" "$(basename "$jj_bin")"
tar -rf "$out/host-tools.tar" -C / System/Library/LaunchAgents/com.apple.replayd.plist

# Include the xctestrun for macOS prebuilt shards and the host's XCTest frameworks for the Xcode-less Linux guest.
cd "$root"
tar -cf "$out/payload.tar" \
  --exclude='*.dSYM' --exclude='*.o' --exclude='*.a' --exclude='*.swiftmodule' --exclude=include \
  "$products"/JayJayUITests_*.xctestrun "$products/Debug" scripts tests/fixtures/formats CONTRIBUTING.md \
  -C "$xctest" Library/Frameworks Library/PrivateFrameworks usr/lib
