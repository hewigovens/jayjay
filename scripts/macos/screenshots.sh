#!/usr/bin/env bash
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

# Usage: screenshots.sh [--vm] <bundle-id> <root> [test-ids...]; --vm, or a locked host screen, captures in the UI-test VM (test-vm.sh) instead of on this desktop. JAYJAY_SCREENSHOT_IMGS replaces docs/imgs.
in_vm=false
if [ "${1:-}" = --vm ]; then
  in_vm=true
  shift
  echo "Capturing in the UI-test VM."
# grep reads the whole stream: with -q it exits on the match, and pipefail turns ioreg's SIGPIPE into "unlocked".
elif ioreg -n Root -d1 | grep '"CGSSessionScreenIsLocked"=Yes' >/dev/null; then
  in_vm=true
  echo "The screen is locked; capturing in the UI-test VM."
else
  echo "Capturing on this desktop."
fi
bundle_id="$1"
screenshot_root="$2"
shift 2
imgs="${JAYJAY_SCREENSHOT_IMGS:-$root/docs/imgs}"

command -v magick >/dev/null || { echo "screenshots need ImageMagick (brew install imagemagick)" >&2; exit 1; }

out="${root}/build/screenshots"
rm -rf "$out"
mkdir -p "$out/ffi"
cargo build -p jayjay-uniffi --features jayjay-core/mock
# Binding generation rebuilds the default core, so retain the isolated library before wrapping it.
cp "$target_dir/debug/libjayjay_uniffi.a" "$out/ffi/libjayjay_uniffi.a"
bash "$root/scripts/macos/ffi.sh" wrap debug "$out/ffi/libjayjay_uniffi.a"
bash "$root/scripts/ssh-helper.sh" "" debug
tests=()
if [ "$#" -eq 0 ]; then
  tests+=(JayJayUITests/ReleaseScreenshots JayJayUITests/OverviewScreenshots)
fi
for test_id in "$@"; do
  case "$test_id" in
    */*) tests+=("JayJayUITests/$test_id") ;;
    *) tests+=("JayJayUITests/ReleaseScreenshots/$test_id") ;;
  esac
done
args=("${tests[@]/#/-only-testing:}")
xcode JayJayUITests Debug "${args[@]}" build-for-testing
status=0
if $in_vm; then
  # Runs in the guest once per appearance pass, after it rebuilds the shared fixtures.
  fixtures='export JAYJAY_SCREENSHOT_APPEARANCE="$pass"; bash scripts/screenshot-fixture.sh "$JAYJAY_SCREENSHOT_ROOT" && JAYJAY_BIN="$products/JayJay.app/Contents/MacOS/JayJay" JAYJAY_DEMO_COMPACT=1 bash scripts/demo-fixture.sh'
  exports="export JAYJAY_SCREENSHOT_ROOT=$(printf %q "$screenshot_root")${TEST_RUNNER_JAYJAY_SCREENSHOT_LANGUAGE:+ JAYJAY_SCREENSHOT_LANGUAGE=$(printf %q "$TEST_RUNNER_JAYJAY_SCREENSHOT_LANGUAGE")}"
  JAYJAY_UI_TEST_VM_OUT="$out/vm" JAYJAY_UI_TEST_VM_PASSES="light dark" JAYJAY_UI_TEST_VM_SETUP="$exports; $fixtures" \
    bash "$root/scripts/macos/test-vm.sh" "$bundle_id" "${tests[@]}" || status=1
else
  bash "${root}/scripts/screenshot-fixture.sh" "${screenshot_root}"
  # The demo's review marks come from the app binary, so it waits for the build.
  JAYJAY_BIN="${app}/Contents/MacOS/JayJay" JAYJAY_DEMO_COMPACT=1 bash "${root}/scripts/demo-fixture.sh"
  for appearance in light dark; do
    # The runner cannot always delete the previous pass's review marks and notes, so each appearance starts clean here.
    rm -f "${screenshot_root}"/*-review-store.json
    TEST_RUNNER_JAYJAY_SCREENSHOT_ROOT="${screenshot_root}" TEST_RUNNER_JAYJAY_SCREENSHOT_APPEARANCE="$appearance" xcode JayJayUITests Debug "${args[@]}" \
      -resultBundlePath "$out/$appearance.xcresult" test-without-building || status=1
    xcrun xcresulttool export attachments --path "$out/$appearance.xcresult" --output-path "$out/$appearance"
  done
fi
mkdir -p "$imgs"
python3 - "$out" "$imgs" <<'PY'
import json, pathlib, subprocess, sys
out, imgs = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
# These are shown at close to full size, where the desktop captured behind their rounded corners is visible.
corner_radius = {"clone-repository": 31, "workspaces": 23}
captures = [
    (attachment["suggestedHumanReadableName"].split("_")[0], manifest.parent / attachment["exportedFileName"])
    for manifest in out.glob("*/manifest.json")
    for test in json.loads(manifest.read_text())
    for attachment in test["attachments"]
    if attachment["exportedFileName"].endswith(".png")
]
# A VM run has no result bundle; its captures are named PNGs under artifacts/<appearance>/<Scene>/<test>/.
captures += [(png.stem, png) for png in out.glob("vm/artifacts/*/*/*/*.png") if png.name != "failure.png"]
for name, source in captures:
    if " " in name:
        continue
    radius = corner_radius.get(name.removesuffix("-dark"))
    if radius:
        rounded = source.with_name(f"{name}-rounded.png")
        subprocess.run(["magick", str(source), "-alpha", "set", "(", "+clone", "-alpha", "transparent", "-fill", "white", "-draw", f"roundrectangle 0,0 %[fx:w-1],%[fx:h-1] {radius},{radius}", ")", "-compose", "DstIn", "-composite", str(rounded)], check=True)
        source = rounded
    subprocess.run(["cwebp", "-quiet", "-q", "90", str(source), "-o", str(imgs / f"{name}.webp")], check=True)
    print(imgs / f"{name}.webp")
PY
exit "$status"
