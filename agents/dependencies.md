# Dependencies

Load this file before bumping a crate, reviewing a Dependabot pull request, or adding a dependency. gpui and the Rust toolchain have their own steps in [Bumping gpui](gpui.md#bumping-gpui).

## Principles

- **Changelog first, for behavior as well as API.** A build that passes does not show a changed default, prompt, or on-disk format. Read the release notes between the two versions before editing the manifest.
- **A bump is its own change.** It holds the manifest, `Cargo.lock`, and the edits the new version forces. Work the new version makes possible goes in a following change.
- **Coupled crates move together.** A second copy of gix or gpui in the tree has incompatible types, so these move as a set or not at all.
  - The `jj-*` crates move as one release, including the `jj-local-working-copy` pin in `crates/jayjay-core/Cargo.toml`.
  - `gix` and `gix-url` stay at the versions that jj-lib release depends on and never run ahead of it.
  - `gpui` and `gpui_platform` share one release version.
- **Releases wait two days.** `global-min-publish-age` in `.cargo/config.toml` rejects younger ones. Wait it out, or ask before bypassing with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`; the answer covers that bump only, and the lockfile is honored without the variable afterwards. A fix for a published security advisory does not wait and needs no approval: take the lowest patched version with the variable set, move only the crates that version requires, and name the early ones in the change description.
- **Validate as wide as the crate reaches.** macOS never compiles the Linux platform crates, so a bump that reaches the GPUI shell also runs `just test-linux`. Windows is covered by pull-request CI.
- **No new duplicates in `Cargo.lock`.** Compare `cargo tree -d` before and after a bump or an addition. When the change brings a second version of a crate the lockfile already has, look for a release or a feature set that shares the existing one before accepting the copy.
- **A new dependency needs a concrete need.** gpui, jj-lib, and gix account for most of the lockfile. Look first for a crate the tree already carries (`cargo tree -i <crate>`), judge a new one by the crates only it pulls in, and turn off default features that are not used.
- **A new dependency starts at its latest release.** `cargo info <crate>` shows it. Take an older one only to avoid a duplicate or to satisfy the two-day wait, and say so in the change.

## Dependabot

`.github/dependabot.yml` opens weekly pull requests for minor and major releases, with `jj-*` and `tree-sitter*` grouped. It skips patch releases; take one with `cargo update -p <crate>` when it fixes something that matters here. `gix`, `gix-url`, and `gpui*` are bumped by hand. A Dependabot pull request gets the same changelog read and validation as a hand bump.

## CI tool checksums

When a tool version changes, verify its release archives against the upstream digests and update their filenames and SHA-256 hashes in `scripts/release-tools.sha256`. WASM CI reads the wasm-bindgen version from `Cargo.lock`. A version bump needs the matching Linux x86_64 archive pin.

## Bumping jj-lib

jj-lib is the library half of a jj release. Config defaults, revset aliases, and command behavior live in jj-cli, which JayJay does not link, so each bump also checks the copies core keeps of them.

1. Read the release notes for CLI behavior as well as library API. The app still runs `jj` for fetch, push, and a few other commands, so a changed flag or a new prompt reaches it. Note any repository format migration for the release notes, since users mix the embedded library with an older or newer CLI.
2. Set `jj-lib` in the root `Cargo.toml` and `jj-local-working-copy` in `crates/jayjay-core/Cargo.toml`, then run `cargo update -p jj-lib -p jj-local-working-copy`. Move `gix` and `gix-url` only when the new jj-lib depends on newer ones.
3. Run `just check-jj-defaults`. It compares `crates/jayjay-core/src/repo/config/revset_aliases.toml` with the `[revset-aliases]` table of jj-cli at the new tag. CI does not run it, so this step is the only check. When it fails, copy the table again and keep the first line of the file.
4. Compare the jj-cli defaults core repeats as literals with `cli/src/config/*.toml` at the new tag. `rg -n "jj-cli|CLI's config|jj's default" crates/jayjay-core/src` lists them. Fetch a file at a tag with:

   ```bash
   gh api 'repos/jj-vcs/jj/contents/cli/src/config/misc.toml?ref=v<version>' -H 'Accept: application/vnd.github.raw'
   ```

5. Add revset functions the release introduces to `crates/jayjay-core/src/revset/functions.rs`. Its test catches a listed function that no longer exists, not a missing new one.
6. Put a `jj` of the same version on `PATH` before running fixtures. `scripts/jj-version.sh` reads the version from `Cargo.toml`. Update the four Linux and Windows `jj` checksums in `scripts/release-tools.sha256` before running GPUI CI or `just test-linux`.
7. Run `just test-rust jayjay-core`, `just test-gpui`, and `just test-linux`.
