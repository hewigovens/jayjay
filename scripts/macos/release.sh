#!/usr/bin/env bash
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

mode="$1"
version="$2"
app_path="$derived_data/Build/Products/Release/$app_name.app"
stamp="$app_path.release-build"
zip_path="$release_dir/$app_name-$version.zip"
staged="$root/build/ssh-helpers"
provisioning_profile="$project/JayJay.provisionprofile"
case "$mode" in
  build) build_number="$3" ;;
  sign)
    channel="$3"
    build_number="$4"
    signing_identity="${DEVELOPER_ID_APPLICATION:-$5}"
    notary_profile="${NOTARY_PROFILE:-notarytool}"
    ;;
  dry-run) ;;
  *) echo "usage: $0 {build <version> <build>|sign <version> <channel> <build> <signing-identity>|dry-run <version>}" >&2; exit 2 ;;
esac
if [[ "$mode" != dry-run ]]; then
  if [[ ! -f "$provisioning_profile" ]]; then
    echo "Missing $provisioning_profile: download the Developer ID profile for dev.hewig.jayjay." >&2
    exit 1
  fi
  bash "$root/scripts/version.sh" check "$version" "$build_number"
  node "$root/scripts/site.mjs" --check
  built="$version $build_number $(jj --ignore-working-copy -R "$root" log --no-graph -r '@-' -T commit_id)"
fi

if [[ "$mode" != sign ]]; then
  # The bundle copies this folder, and locally built helpers must not ship.
  rm -rf "$app_path" "$stamp" "$staged"
  mkdir -p "$staged"
  bash "$root/scripts/macos/build.sh" Release
  if [[ "$mode" == build ]]; then
    echo "$built" > "$stamp"
    echo "Built $app_path. Run 'just sign' with the keychain unlocked."
    exit 0
  fi
elif [[ ! -d "$app_path" || "$(cat "$stamp" 2>/dev/null)" != "$built" ]]; then
  echo "$app_path was not built for $version ($build_number) on the current main. Run 'just release-build' first." >&2
  exit 1
fi

# Debug bundles copy the same folder and must not pick up the release manifest.
trap 'rm -f "$staged/manifest.json"' EXIT
bash "$root/scripts/macos/ssh-helpers.sh" "$version"
helpers="$app_path/Contents/Resources/ssh-helpers"
rm -rf "$helpers"
mkdir -p "$helpers"
cp "$staged/manifest.json" "$helpers/"
if [[ "$mode" == sign ]]; then
  echo "Signing with ${signing_identity}..."
  cp "$provisioning_profile" "$app_path/Contents/embedded.provisionprofile"
  find "$app_path" -type f \( -name "*.dylib" -o -perm +111 \) -not -name "*.swift*" | while IFS= read -r binary; do
    codesign --force --timestamp --options runtime --sign "${signing_identity}" "$binary" 2>/dev/null || true
  done
  find "$app_path" \( -name "*.xpc" -o -name "*.app" -o -name "*.framework" -o -name "*.plugin" -o -name "*.docktileplugin" \) | sort -r | while IFS= read -r bundle; do
    codesign --force --timestamp --options runtime --sign "${signing_identity}" "$bundle"
  done
  codesign --force --timestamp --options runtime --entitlements "$project/JayJay.entitlements" --sign "${signing_identity}" "$app_path"
  codesign --verify --deep --strict --verbose=2 "$app_path"
fi
mkdir -p "$release_dir"
bash "$root/scripts/archive-release-dsym.sh" "$app_path.dSYM" "$release_dir/$app_name-$version.dSYM.zip"
if [[ "$mode" == dry-run ]]; then
  rm -rf "${release_dir}/${app_name}.app"
  cp -R "$app_path" "${release_dir}/"
  codesign --force --sign - "${release_dir}/${app_name}.app/Contents/MacOS/jayjay-cli"
  codesign --force --sign - "${release_dir}/${app_name}.app"
  app_path="$release_dir/$app_name.app"
fi
bash "$root/scripts/package-release-zip.sh" "$app_path" "$zip_path"
if [[ "$mode" == dry-run ]]; then
  bash "${root}/scripts/verify-release.sh" archive \
    "$zip_path" signed
  shasum -a 256 "$zip_path" | cut -d' ' -f1 > "$zip_path.sha256"
  echo "Dry run release: $zip_path"
  cat "$zip_path.sha256"
  exit 0
fi

echo "Submitting for notarization with profile ${notary_profile}..."
xcrun notarytool submit "$zip_path" \
  --keychain-profile "${notary_profile}" ${NOTARY_KEYCHAIN:+--keychain "$NOTARY_KEYCHAIN"} --wait
xcrun stapler staple "$app_path"
xcrun stapler validate "$app_path"
bash "${root}/scripts/package-release-zip.sh" "$app_path" \
  "$zip_path"
bash "${root}/scripts/verify-release.sh" archive \
  "$zip_path" notarized
shasum -a 256 "$zip_path" | cut -d' ' -f1 > "$zip_path.sha256"

sparkle_bin=$(find "${derived_data}" -name "sign_update" -type f 2>/dev/null | head -1)
if [ -z "$sparkle_bin" ] || [ ! -x "$sparkle_bin" ]; then
  echo "Could not locate Sparkle sign_update under ${derived_data}." >&2
  exit 1
fi
sign_output=$("$sparkle_bin" "$zip_path" 2>&1) || {
  echo "Error: Sparkle sign_update failed: $sign_output" >&2
  exit 1
}
sig=$(printf '%s' "$sign_output" | grep -o 'sparkle:edSignature="[^"]*"' | cut -d'"' -f2 || true)
if [ -z "$sig" ]; then
  echo "Error: no Sparkle edSignature in sign_update output: $sign_output" >&2
  exit 1
fi
python3 "${root}/scripts/update-appcast.py" "${version}" "${build_number}" "${app_name}" "$zip_path" "${root}/docs/appcast.xml" "$sig" "${channel}"
node "${root}/scripts/site.mjs"

echo
echo "Local artifacts ready. After committing, push the v${version} tag first,"
echo "run 'just shell::publish' to create a public GitHub release, upload the zip, verify the asset,"
echo "then push main and the Homebrew tap."
