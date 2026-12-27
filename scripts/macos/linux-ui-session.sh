#!/bin/bash
# Runs inside the darwin-linux-runner macOS guest at login: rebuilds the fixtures, runs the scenes, and retries up to three failed tests once with fresh fixtures.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
exec >ui.log 2>&1 </dev/null
trap 'echo $? > status.tmp; mv status.tmp status' EXIT
export PATH="/usr/local/bin:$PATH"
bundle_id=dev.hewig.jayjay
products="$PWD/build/DerivedData/Build/Products/Debug"
scope="$(cat scope 2>/dev/null || true)"
# The runner is sandboxed, so its own container is the only place it can leave screenshots.
artifacts="$HOME/Library/Containers/com.jayjay.JayJayUITests.xctrunner/Data/Library/Caches/ui-test-artifacts"

defaults -currentHost write com.apple.screensaver idleTime 0
defaults write com.apple.screensaver askForPassword 0
defaults write com.apple.WindowManager StandardHideWidgets -bool true
defaults write com.apple.WindowManager StageManagerHideWidgets -bool true
# On a fresh guest boot Dock creates its initial plist asynchronously; wait for it before clearing pinned apps so accessibility does not misidentify the test build.
for _ in $(seq 1 30); do
  [[ -f "$HOME/Library/Preferences/com.apple.dock.plist" ]] && pgrep -x Dock >/dev/null && break
  sleep 0.5
done
defaults write com.apple.dock persistent-apps -array
defaults write com.apple.dock tilesize 32
killall Dock || true
until [[ -e /tmp/darwin-runner-ready ]]; do sleep 0.5; done

/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$products/JayJay.app" || true

run_tests() {
  local test_scope="$1"
  rm -rf "$artifacts"
  bash scripts/ui-test-fixtures.sh "$bundle_id" >fixtures.log 2>&1 || { cat fixtures.log; return 1; }
  env DYLD_FRAMEWORK_PATH="$products:$products/PackageFrameworks:$PWD/Library/Frameworks" DYLD_LIBRARY_PATH="$products:$PWD/usr/lib" \
    JAYJAY_UI_TEST_APP="$products/JayJay.app" JAYJAY_UI_TEST_ARTIFACTS="$artifacts" JAYJAY_UI_TEST_SKIP_CAPTURES=1 \
    "$products/JayJayUITests-Runner.app/Contents/MacOS/JayJayUITests-Runner" --run-as-tool ${test_scope:+-XCTest "$test_scope"}
}

run_tests "$scope"
status=$?
if [[ $status -ne 0 ]] && grep -Eq "^Test Suite '(Selected|All) tests' failed" ui.log; then
  failed_lines="$(sed -nE "s/^Test Case '-\[JayJayUITests\.([^ ]+) ([^]]+)\]' failed.*/\1\/\2/p" ui.log | sort -u)"
  failed_count="$(printf '%s\n' "$failed_lines" | grep -c . || true)"
  if (( failed_count >= 1 && failed_count <= 3 )); then
    failed_scope="$(printf '%s\n' "$failed_lines" | paste -sd, -)"
    echo "::warning::Retrying $failed_count failed test(s) with fresh fixtures: $failed_scope"
    run_tests "$failed_scope"
    status=$?
  fi
fi

mkdir -p out
[[ ! -f fixtures.log ]] || cp fixtures.log out/
[[ ! -f "$HOME/Library/Application Support/$bundle_id/logs/jayjay.log" ]] || cp "$HOME/Library/Application Support/$bundle_id/logs/jayjay.log" out/jayjay.log
[[ ! -d "$artifacts" ]] || cp -R "$artifacts" out/artifacts
exit "$status"
