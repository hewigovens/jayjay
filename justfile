set unstable
set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

root := justfile_directory()

mod shell
mod worker 'infra/worker.just'

default:
  @just list

list:
  @echo "just list              Show available commands"
  @echo "just test-rust crate   Package-scoped cargo test (inner loop)"
  @echo "just test-wasm         Link the portable UniFFI WASM surface with LLVM clang"
  @echo "just test-ui [test-ids] UI tests; pass test ids to run some scenes"
  @echo "just test-applescript   AppleScript automation test against an isolated app copy"
  @echo "just test-ui-vm [test-ids] UI tests in a macOS VM clone (VMPal)"
  @echo "just test-ui-shard i n UI tests for slice i (or lo-hi) of n, balanced by test count; CI shards"
  @echo "just test              All workspace Rust tests (publish)"
  @echo "just test-app          Run macOS app tests"
  @echo "just test-gpui         Run GPUI shell tests (via shell::gpui-test, needs jj on PATH)"
  @echo "just test-linux        Run the Rust tests on Linux with Apple container"
  @echo "just ffi               Rebuild UniFFI Swift bindings"
  @echo "just format            Format Rust, Swift, and web sources (publish)"
  @echo "just lint              Lint Rust (clippy), Swift (swiftlint), and web (tsc, oxlint) (publish)"
  @echo "just check-jj-defaults Compare the bundled jj revset aliases with jj-cli at the jj-lib pin (network)"
  @echo "just profile diff|refresh [--alloc] args  Hotpath profile of jj-diff or a repo refresh"
  @echo "just site [--check]    Expand the shared site head/nav/footer and generate the translated landing pages"
  @echo "just clean             Remove generated build artifacts"
  @echo "just build             Build the macOS app"
  @echo "just run               Build and launch the app"
  @echo "just run /path/to/repo Build and launch the app for a repo"
  @echo "just release           Build, sign, notarize, and package for release"
  @echo "just release-dry-run   Build and package without signing/notarization"
  @echo "just package-rex [target]  Package the Rex plugin and review helper"
  @echo "just install-rex       Install the Rex plugin in the local config"
  @echo "just install-cli       Install the jayjay launcher into ~/.local/bin"
  @echo "just gpui [path]       Build and launch GPUI; reopen the last repo when no path is given"
  @echo "just gpui-appimage     Build the GPUI Linux AppImage"
  @echo "just gpui-windows      Cross-build the x64 Windows GPUI exe for VM testing"
  @echo "just worker::list      Show Cloudflare Worker/D1 recipes"

# Inner-loop Rust tests. Example: just test-rust jayjay-core
# just test-rust jayjay-core working_copy
# just test-rust jayjay-core --lib wrap
test-rust crate *args:
  cargo test -p "{{crate}}" {{args}}

package-rex target="":
  bash "{{root}}/scripts/package-rex.sh" "$1"

install-rex:
  bash "{{root}}/scripts/package-rex.sh" "" --install

ssh-helper target="" profile="debug":
  bash "{{root}}/scripts/ssh-helper.sh" "{{target}}" "{{profile}}"

test-wasm:
  bash "{{root}}/scripts/test-wasm.sh"

test:
  cargo test --workspace

# Example: just profile diff sbs; just profile refresh ~/src/repo graph; just profile refresh --alloc ~/src/repo
# Scenarios and caveats: crates/jj-diff/benches/profile_diff.md, crates/jayjay-core/benches/profile_refresh.md
profile kind *args:
  #!/usr/bin/env bash
  set -euo pipefail
  shift
  features=hotpath
  if [[ "${1:-}" == --alloc ]]; then
    features=hotpath-alloc
    shift
  fi
  case "{{kind}}" in
    diff) crate=jj-diff bench=profile_diff ;;
    refresh) crate=jayjay-core bench=profile_refresh ;;
    *) echo "usage: just profile diff|refresh [--alloc] [args...]" >&2; exit 1 ;;
  esac
  HOTPATH_METRICS_SERVER_OFF=1 cargo bench --locked -p "$crate" --bench "$bench" --features "$features" -- "$@"

test-app:
  just shell::test

test-ui *test_ids:
  just shell::ui-test {{test_ids}}

# Uses an isolated app copy and its own defaults domain, so it never touches an installed build.
test-applescript: build
  bash "{{root}}/scripts/test-applescript.sh" "{{root}}/build/DerivedData/Build/Products/Debug/JayJay.app"

test-ui-vm *test_ids:
  just shell::ui-test-vm {{test_ids}}

# Balance whole UI scene classes across count slices by test-method count (every test relaunches the app), so CI can split the serial XCUITest bundle across runners; index is a 1-based slice or inclusive range (e.g. 1-3) and `recipe` selects the shell runner (ui-test builds, ui-test-prebuilt reuses a ui-test-build output, --print lists scenes).
test-ui-shard index count recipe="shell::ui-test":
  bash "{{root}}/scripts/test-ui-shard.sh" "$@"

test-gpui:
  just shell::gpui-test

# Linux-only modules never compile on macOS. Example: just test-linux -p jayjay-gpui menu_item
test-linux *args='--workspace':
  bash "{{root}}/scripts/test-linux.sh" "$@"

build:
  just shell::build

fix:
  jj fix

ffi:
  just shell::ffi

run repo='':
  @just shell::run "$1"

gpui repo='':
  just shell::gpui-run "$1"

gpui-appimage:
  just shell::gpui-appimage

gpui-windows:
  just shell::gpui-windows

format:
  cargo fmt
  just shell::format
  npm run format

lint:
  cargo clippy --workspace --all-targets -- -D warnings
  just shell::lint
  npm run format:check
  npm run check --workspaces
  just lint-i18n

lint-i18n:
  bash "{{root}}/scripts/lint-i18n.sh"

check-jj-defaults:
  bash "{{root}}/scripts/check-jj-defaults.sh"

site *args:
  node "{{root}}/scripts/site.mjs" "$@"

clean:
  cargo clean
  just shell::clean

set-version new_version new_build:
  just shell::set-version "{{new_version}}" "{{new_build}}"

check-version:
  just shell::check-version

verify-release-base:
  just shell::verify-release-base

release:
  just worker::check-migrations
  just shell::release

release-build:
  just worker::check-migrations
  just shell::release-build

sign:
  just shell::sign

release-dry-run:
  just worker::check-migrations
  just shell::release-dry-run

install-cli:
  cargo build --release -p jayjay-cli
  mkdir -p "$HOME/.local/bin"
  cp "target/release/jayjay" "$HOME/.local/bin/jayjay"
  @echo "Installed jayjay to $HOME/.local/bin/jayjay"
