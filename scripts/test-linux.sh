#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
containerfile="$root/scripts/linux-test/Containerfile"
rust_version="$(sed -n 's/^channel = "\([^"]*\)"/\1/p' "$root/rust-toolchain.toml")"
[[ -n "$rust_version" ]] || { echo "Missing channel in rust-toolchain.toml" >&2; exit 1; }
jj_version="$(bash "$root/scripts/jj-version.sh")"
command -v container >/dev/null || { echo "Install Apple's container CLI: brew install container; container system start" >&2; exit 1; }

image_key="$({
  printf '%s\n' "$rust_version" "$jj_version"
  cat "$containerfile" "$root/scripts/install-release-tool.sh" "$root/scripts/release-tools.sha256"
} | shasum -a 256 | cut -c 1-16)"
image="jayjay-linux-test:$image_key"
cache="jayjay-linux-test"

if ! container image inspect "$image" >/dev/null 2>&1; then
  (
    context=$(mktemp -d)
    trap 'rm -rf "$context"' EXIT
    cp "$containerfile" "$context/"
    url="https://github.com/jj-vcs/jj/releases/download/v$jj_version/jj-v$jj_version-aarch64-unknown-linux-musl.tar.gz"
    bash "$root/scripts/install-release-tool.sh" "$url" ./jj "$context/jj" --pinned
    container build --platform linux/arm64 \
      --build-arg "RUST_VERSION=$rust_version" \
      --tag "$image" "$context"
  )
fi
if ! container volume inspect "$cache" >/dev/null 2>&1; then
  container volume create -s 16G "$cache"
fi
printf 'Linux test image: %s; cache volume: %s\n' "$image" "$cache" >&2

# Another run may be using the build output, so only a lone run clears it.
clean=1
if container list | grep "^$cache-" >/dev/null; then clean=0; fi

[[ $# -gt 0 ]] || set -- --workspace
exec container run --rm --name "$cache-$$" --platform linux/arm64 \
  --cpus "${JAYJAY_LINUX_CPUS:-6}" --memory "${JAYJAY_LINUX_MEMORY:-10G}" \
  --mount "type=bind,source=$root,target=/source,readonly" \
  --mount "type=volume,source=$cache,target=/cache" \
  --env CARGO_HOME=/cache/cargo --env CARGO_TARGET_DIR=/cache/target \
  --env CARGO_INCREMENTAL=0 --env "CLEAN_CACHE=$clean" \
  --env CARGO_PROFILE_DEV_DEBUG=0 --env CARGO_PROFILE_TEST_DEBUG=0 \
  "$image" bash -euo pipefail -c '
    free_gb=$(df --output=avail -BG /cache | tail -1 | tr -dc 0-9)
    if (( CLEAN_CACHE && free_gb < 6 )); then
      echo "Only ${free_gb}G free in the cache volume; clearing old build output" >&2
      rm -rf /cache/target
    fi
    mkdir /workspace
    # Host Git/JJ metadata can point outside the bind mount and break Git config reads.
    tar -C /source --exclude=./.git --exclude=./.jj --exclude=./target --exclude=./build --exclude=.build -cf - . | tar -C /workspace -xf -
    cd /workspace
    exec cargo test --locked "$@"
  ' bash "$@"
