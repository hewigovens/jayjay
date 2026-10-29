#!/usr/bin/env bash
# Moves the open omarchy-pkgs pull request to the released AppImages; once it has merged, Omarchy's upstream.watch follows releases.
set -euo pipefail
source "$(dirname "$0")/common.sh"

version=$1 checksums=$2
upstream=omacom/omarchy-pkgs package=pkgbuilds/jayjay-appimage

pr=$(open_package_pr "$upstream" "$package")
if [[ -z $pr ]]; then
  echo 'No open omarchy-pkgs pull request to update.'
  exit
fi
read -r number fork branch <<<"$pr"

checkout=$(mktemp -d)
trap 'rm -rf "$checkout"' EXIT
clone_pr_branch "$fork" "$branch" "$package" "$checkout"
pkgbuild=$checkout/$package/PKGBUILD
submitted=$(sed -n 's/^pkgver=//p' "$pkgbuild")
license=$(sha256sum "$(dirname "$0")/../../LICENSE" | cut -d' ' -f1)
x86_64=$(cut -d' ' -f1 "$checksums/jayjay-gpui-x86_64.AppImage.sha256")
aarch64=$(cut -d' ' -f1 "$checksums/jayjay-gpui-aarch64.AppImage.sha256")
sed -e "s/^pkgver=.*/pkgver=$version/" -e 's/^pkgrel=.*/pkgrel=1/' -e "s/^sha256sums=.*/sha256sums=('$license')/" \
  -e "s/^sha256sums_x86_64=.*/sha256sums_x86_64=('$x86_64')/" -e "s/^sha256sums_aarch64=.*/sha256sums_aarch64=('$aarch64')/" \
  "$pkgbuild" >"$pkgbuild.new"
mv "$pkgbuild.new" "$pkgbuild"
body=$(gh pr view "$number" --repo "$upstream" --json body --jq .body)
update_pr "$checkout" "Update JayJay AppImages to $version" "$upstream" "$number" "body=${body//$submitted/$version}"
