#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
project="$root/shell/mac"
target_dir="$root/target"
derived_data="$root/build/DerivedData"
app_name=JayJay
app="$derived_data/Build/Products/Debug/$app_name.app"
release_dir="$root/build/release"
xcframework="$project/JayJayFFI.xcframework"
swift_out="$project/Sources/JayJayCore"

xcode() {
  local scheme="$1" configuration="$2"
  shift 2
  # Release keeps real source paths for crash reports, and CI starts with an empty cache.
  if [[ "$configuration" == Debug && -z "${CI:-}" ]]; then
    set -- \
      COMPILATION_CACHE_ENABLE_CACHING=YES \
      COMPILATION_CACHE_CAS_PATH="$HOME/Library/Caches/jayjay-xcode-cas" \
      COMPILATION_CACHE_LIMIT_SIZE=5G \
      {SWIFT,CLANG}_ENABLE_PREFIX_MAPPING=YES \
      {SWIFT,CLANG}_OTHER_PREFIX_MAPPINGS="$root=/^root" \
      "$@"
  fi
  xcodebuild \
    -project "$project/JayJay.xcodeproj" \
    -scheme "$scheme" \
    -configuration "$configuration" \
    -sdk macosx \
    -derivedDataPath "$derived_data" \
    "$@" | xcbeautify
}
