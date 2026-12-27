#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
case "$target" in
  aarch64-apple-darwin) platform=darwin-arm64 ;;
  x86_64-apple-darwin) platform=darwin-x64 ;;
  *) echo "Unsupported Rex target: $target" >&2; exit 2 ;;
esac
cargo build --locked --release -p jayjay-core --bin jayjay-review \
  --target "$target" --no-default-features --features repository,watchman
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
name="jayjay-rex-$platform-$version"
mkdir -p build/rex
stage="$(mktemp -d build/rex/.package.XXXXXXXX)"
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
cp plugins/rex/{init.lua,dashboard.lua,diff.lua,install.sh,README.md} LICENSE \
  "target/$target/release/jayjay-review" "$stage/$name/"
export COPYFILE_DISABLE=1
tar -czf "$stage/$name.tar.gz" -C "$stage" "$name"
(
  cd "$stage"
  if command -v sha256sum >/dev/null; then
    sha256sum "$name.tar.gz"
  else
    shasum -a 256 "$name.tar.gz"
  fi > "$name.tar.gz.sha256"
)
mv "$stage/$name.tar.gz" "$stage/$name.tar.gz.sha256" build/rex/
echo "build/rex/$name.tar.gz"
if [[ "${2:-}" == --install ]]; then
  bash "$stage/$name/install.sh"
fi
