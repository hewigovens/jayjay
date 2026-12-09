# Contributing to JayJay

JayJay uses [Jujutsu](https://github.com/jj-vcs/jj) for version control, not git.

## Before you start

- **New features:** [Open an issue](https://github.com/hewigovens/jayjay/issues/new) before starting implementation so the proposal can be discussed and tracked.
- **Bug fixes:** You may submit a pull request directly. Link an existing issue when one is available and describe the bug and fix in the pull request.

## Setup

Building the macOS app requires macOS 26+, Xcode 27+, and rustup, which installs the Rust toolchain pinned in `rust-toolchain.toml`. Bootstrap the remaining tools and configure `jj fix` with:

```bash
./scripts/setup.sh
```

The script installs Homebrew and Rust when needed, installs the tools in [Brewfile](Brewfile) and the web workspace dependencies (`npm ci`), and initializes a colocated jj workspace. Building and running the app needs no Node; `just lint`, `just format`, and `jj fix` on `web/` do.

Xcode must be installed separately. After installing it, select it and finish its first-run setup:

```bash
sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -license accept
sudo xcodebuild -runFirstLaunch
```

Optional on a development machine:

- **UI tests without a password prompt:** `sudo automationmodetool enable-automationmode-without-authentication` stops macOS asking for a password each time XCUITest enables Automation Mode (`just test-ui`).
- **Build cache:** `cargo install --locked mbx`, then `mbx setup`, shares compiled Rust work across checkouts and sibling workspaces. `mbx setup` prints the path of its `cargo` shim and does not edit shell startup files; put the shim's directory ahead of `~/.cargo/bin` on `PATH`, or let it add a mise wrapper if you use mise. Builds work without it, uncached.

## Development

Business logic belongs in the Rust core. The SwiftUI and GPUI shells render state and dispatch actions. Read [AGENTS.md](AGENTS.md) and its focused guides before making architectural or shell-specific changes.

Common commands:

```bash
just test-rust <crate>   # Package-scoped Rust tests (inner loop)
just test-ui <test-id>   # One XCUITest scene
just test                # All workspace Rust tests (publish)
just test-app            # Swift unit tests
just test-gpui           # GPUI component tests
just lint                # Clippy + SwiftLint + web tsc/oxlint (publish)
just format              # rustfmt + SwiftFormat + oxfmt (publish)
just build               # macOS app (not the inner loop)
just run                 # Build and launch
```

Run `just list` for the full command list. See [AGENTS.md](AGENTS.md) for the feature loop: sibling jj workspaces, delayed lint/format, and which docs wait for release.

## Testing

New features need focused unit coverage and UI flow coverage when behavior reaches the UI. Behavioral bug fixes should include the regression test that would have caught them; appearance-only corrections follow the [visual change workflow](agents/design.md#visual-change-workflow). See the [testing guide](agents/testing.md) for test placement, fixtures, and UI-test conventions.

## Pull requests

Before publishing code changes, do the two cleanup rounds from [AGENTS.md](AGENTS.md) (dedupe, simplify, delete what the change left dead), then run the tests relevant to your change and `just lint` (after `web/` edits, `npm run format` first). For documentation-only changes, check the diff, local links, and command references; build the app only when verifying runtime presentation or bundled content. Write the change description as a concise summary, a blank line, and a body explaining what changed and why.

Publish changes by pushing a jj bookmark. See the [pull request workflow](agents/pull-requests.md) for creating, updating, stacking, and landing GitHub pull requests.

Pull requests for new UI features must include screenshots or a demo video so reviewers can evaluate the user-visible behavior.

## Documentation

User-facing docs (the [web guide](https://jayjay.hewig.dev/guide.html), Help Book, FAQ, `docs/llms.txt`, README feature lists, and the shell-parity matrix) update in the [release](agents/release.md) shipped-docs pass, not in feature PRs.

Explicit documentation requests can update the requested docs outside the release pass; see [AGENTS.md](AGENTS.md#user-facing-docs).

Update this contributing guide when the **contributor** workflow changes. Update `agents/*.md` in a feature change only when the agent/contributor contract actually changed.
