#!/usr/bin/env bash
# Packs the SSH helpers CI built from main@origin's helper sources as gzipped release assets; the app bundles only manifest.json and downloads a host's helper on first connect.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

version="$1"
repo=hewigovens/jayjay
targets=(aarch64-apple-darwin x86_64-apple-darwin aarch64-unknown-linux-musl x86_64-unknown-linux-musl aarch64-pc-windows-msvc x86_64-pc-windows-msvc)
staged="$root/build/ssh-helpers"
assets="$release_dir/ssh-helpers"
commit=$(jj --ignore-working-copy -R "$root" log --no-graph -r 'main@origin' -T 'commit_id')
inputs=()
while IFS= read -r path; do
  inputs+=("root-glob:\"$path\"")
done < <(awk '/^  push:/ { on = 1 } /^[a-z]/ { on = 0 } on && /^ +- "/ { gsub(/^ +- "|"$/, ""); print }' "$root/.github/workflows/ssh-helpers.yml")
[[ ${#inputs[@]} -gt 0 ]] || { echo "Could not read the helper build paths from the SSH helpers workflow." >&2; exit 1; }

# A run for an older main commit is reused while the paths that trigger the workflow are unchanged since.
find_run() {
  local runs id sha
  runs=$(gh run list -R "$repo" --workflow ssh-helpers.yml --branch main --limit 20 --json databaseId,headSha,event,status,conclusion \
    --jq '.[] | select(.event != "pull_request" and (.status != "completed" or .conclusion == "success")) | "\(.databaseId) \(.headSha)"') || return
  while read -r id sha; do
    if [[ -z "$(jj --ignore-working-copy -R "$root" diff --from "$sha" --to "$commit" --summary "${inputs[@]}" 2>/dev/null || echo unknown)" ]]; then
      echo "$id"
      return
    fi
  done <<<"$runs"
}
# SSH_HELPER_ARTIFACTS names a folder of ssh-helper-<target>.tgz files to pack when CI cannot get a runner for one.
if [[ -z "${SSH_HELPER_ARTIFACTS:-}" ]]; then
  run=$(find_run)
  if [[ -z "$run" ]]; then
    echo "Starting the SSH helpers workflow for $commit"
    gh workflow run ssh-helpers.yml -R "$repo" --ref main
    for _ in {1..24}; do
      sleep 5
      run=$(find_run)
      [[ -n "$run" ]] && break
    done
    [[ -n "$run" ]] || { echo "No SSH helpers run started for $commit; is main@origin still the head of main?" >&2; exit 1; }
  fi
  for attempt in 1 2 3; do
    gh run watch "$run" -R "$repo" --exit-status --compact -i 30 >/dev/null && break
    if [[ $attempt == 3 || "$(gh run view "$run" -R "$repo" --json status --jq .status || true)" == completed ]]; then
      echo "SSH helpers run $run failed: gh run view $run -R $repo" >&2
      exit 1
    fi
    sleep 10
  done
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [[ -n "${SSH_HELPER_ARTIFACTS:-}" ]]; then
  mkdir -p "$work/artifacts/local"
  cp "$SSH_HELPER_ARTIFACTS"/ssh-helper-*.tgz "$work/artifacts/local/"
else
  gh run download "$run" -R "$repo" --dir "$work/artifacts"
fi
rm -rf "$staged" "$assets"
mkdir -p "$staged" "$assets" "$work/helpers"

entries=()
for target in "${targets[@]}"; do
  tar -xzf "$work"/artifacts/*/"ssh-helper-$target.tgz" -C "$work/helpers"
  executable="$work/helpers/$target/jayjay-ssh"
  [[ "$target" == *-windows-msvc ]] && executable+=.exe
  # A link in the artifact would publish whatever local file it points at.
  if [[ -n "$(find "$work/helpers" -type l)" || ! -f "$executable" ]]; then
    echo "The $target artifact must contain only the helper as a regular file." >&2
    exit 1
  fi
  [[ "$target" == *-apple-darwin ]] && bash "$root/scripts/verify-ssh-helper.sh" "$target" "$executable"
  asset="jayjay-ssh-$target.gz"
  gzip -9 -n -c "$executable" > "$assets/$asset"
  sha256=$(shasum -a 256 "$executable" | cut -d' ' -f1)
  entries+=("\"$target\":{\"url\":\"https://github.com/$repo/releases/download/v$version/$asset\",\"sha256\":\"$sha256\"}")
done

(IFS=,; printf '{%s}\n' "${entries[*]}") > "$staged/manifest.json"
cp "$staged/manifest.json" "$assets/ssh-helpers.json"
