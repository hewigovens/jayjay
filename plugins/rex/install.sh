#!/usr/bin/env bash
set -euo pipefail
source_dir="$(cd "$(dirname "$0")" && pwd)"
config="${REX_CONFIG:-${XDG_CONFIG_HOME:-$HOME/.config}/rex/init.lua}"
plugins="$(dirname "$config")/plugins"
dest="$plugins/jayjay"
line='require("plugins.jayjay").setup()'
command -v rex >/dev/null || { echo "Install Rex first." >&2; exit 1; }
command -v jj >/dev/null || { echo "Install jj first." >&2; exit 1; }
"$source_dir/jayjay-review" --help >/dev/null
if [[ -L "$dest" || ( -e "$dest" && ! -f "$dest/.jayjay-rex-installed" ) ]]; then
  echo "Existing unmanaged plugin at $dest. Move it aside before installing." >&2
  exit 1
fi
if [[ -L "$config" && ! -f "$config" ]]; then
  echo "Cannot install through a broken config symlink: $config" >&2
  exit 1
fi
loads_module() {
  grep -Eq "^[[:space:]]*(local[[:space:]]+[[:alnum:]_]+[[:space:]]*=[[:space:]]*)?require[ (]*['\"]$1['\"]" "$config"
}
if [[ -f "$config" ]] && loads_module jayjay; then
  echo "Remove the older require(\"jayjay\") and separate diff registration from $config first." >&2
  exit 1
fi
mkdir -p "$plugins"
stage="$(mktemp -d "$plugins/.jayjay.XXXXXXXX")"
cleanup() {
  if [[ -f "$stage/restore" ]]; then cat "$stage/restore" > "$config"; fi
  if [[ -f "$stage/created" ]]; then rm -f "$config"; fi
  if [[ ! -d "$stage/new" && -f "$dest/.jayjay-rex-installed" ]]; then mv "$dest" "$stage/failed"; fi
  if [[ -d "$stage/old" ]]; then mv "$stage/old" "$dest"; fi
  rm -rf "$stage"
}
mkdir "$stage/new"
trap cleanup EXIT
cp "$source_dir"/{init.lua,dashboard.lua,diff.lua,jayjay-review,LICENSE,README.md} "$stage/new/"
touch "$stage/new/.jayjay-rex-installed"
if [[ -d "$dest" ]]; then mv "$dest" "$stage/old"; fi
mv "$stage/new" "$dest"
if [[ ! -f "$config" ]]; then
  touch "$stage/created"
  printf '%s\n' "$line" > "$config"
elif ! loads_module 'plugins[.]jayjay'; then
  cp "$config" "$stage/original"
  mv "$stage/original" "$stage/restore"
  printf '\n%s\n' "$line" >> "$config"
fi
REX_CONFIG="$config" rex config check > "$stage/check" || { cat "$stage/check" >&2; exit 1; }
trap - EXIT
rm -rf "$stage"
echo "Installed JayJay in $dest. Run rex config reload on the target server."
