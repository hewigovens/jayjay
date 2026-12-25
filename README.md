# JayJay

![macOS](https://img.shields.io/badge/macOS-26-blue)
[![Linux](https://img.shields.io/badge/Linux-GPUI-93c5fd?style=flat-square&logo=linux&logoColor=white&labelColor=1e1e2e)](#linux)
![Rust](https://img.shields.io/badge/rust-1.100.0%2B-orange)
[![Release](https://img.shields.io/github/v/release/hewigovens/jayjay?include_prereleases)](https://github.com/hewigovens/jayjay/releases)
[![Downloads](https://img.shields.io/github/downloads/hewigovens/jayjay/total?style=flat-square&color=a6e3a1&labelColor=1e1e2e)](https://github.com/hewigovens/jayjay/releases)
[![Discord](https://img.shields.io/badge/Discord-join-5865f2?style=flat-square&logo=discord&logoColor=white&labelColor=1e1e2e)](https://discord.gg/ekknRNkVrT)
[![Ask DeepWiki](https://img.shields.io/badge/DeepWiki-ask-5b6ee1?style=flat-square&labelColor=1e1e2e)](https://deepwiki.com/hewigovens/jayjay)

[![CI](https://github.com/hewigovens/jayjay/actions/workflows/ci.yml/badge.svg)](https://github.com/hewigovens/jayjay/actions/workflows/ci.yml)
[![GPUI CI](https://github.com/hewigovens/jayjay/actions/workflows/gpui-ci.yml/badge.svg)](https://github.com/hewigovens/jayjay/actions/workflows/gpui-ci.yml)
[![Cargo Audit](https://github.com/hewigovens/jayjay/actions/workflows/cargo-audit.yml/badge.svg)](https://github.com/hewigovens/jayjay/actions/workflows/cargo-audit.yml)
[![AppImage](https://github.com/hewigovens/jayjay/actions/workflows/appimage.yml/badge.svg)](https://github.com/hewigovens/jayjay/actions/workflows/appimage.yml)
[![hotpath-cloud](https://img.shields.io/endpoint?url=https://hotpath.rs/badge-cloud.json)](https://hotpath.rs/app/repos/hewigovens/jayjay)

**JayJay is a native GUI for [Jujutsu](https://github.com/jj-vcs/jj) on macOS and Linux, with a Windows beta, a web diff viewer, and reusable Rust and React libraries for diff and review tooling.**

- **macOS:** native SwiftUI app.
- **Linux:** GPUI app. Its macOS build is for development.
- **Windows:** GPUI beta, available from WinGet, the Microsoft Store, or as a portable ZIP.
- **Web:** [JayJay Diff](https://diff.hewig.dev) for public GitHub pull requests and comparisons, built with the reusable React review UI.
- **Rust libraries:** diffing, review state, repository operations, and app bindings.


## JayJay App

JayJay is a fast, keyboard-friendly GUI for people who use jj every day.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/imgs/home-dark.webp">
    <img src="docs/imgs/home.webp" width="100%" alt="JayJay — change graph, bookmarks, and side-by-side code review">
  </picture>
</p>

### Highlights

- **Remote work over SSH:** browse and change a jj workspace on a macOS, Linux, or Windows host. Repository operations run there and review notes stay on your machine. [Connection guide](https://jayjay.hewig.dev/guide.html#remote)
- **History:** a DAG of changes with bookmarks, tags, conflicts, divergent changes, and other workspaces' working copies; a revset bar with completion and presets; drag a change or a whole selection to rebase it, or drag bookmarks and `@` to move them.
- **Diffs:** scroll through every file in one unified or side-by-side view. Jump between moved blocks, expand context, and see renames and word-level edits. An optional syntax-aware diff emphasizes only the code that changed. Tree-sitter highlights source and build files including Rust, Haskell, Dockerfile, and Just. Compare images side by side, by swipe, or with an onion skin. Preview SVG, Markdown, HTML, notebooks, CSV/TSV, SARIF, and property lists. Edit working-copy files in place.
- **Review:** turn on review mode for a mutable change. Local file and per-hunk review marks survive edits and rebases. Leave line-anchored notes; the `jayjay review` CLI lets coding agents read and resolve them or pre-mark mechanical files.
- **Compare and inspect:** interdiff between revisions or bookmarks, divergent-version compare, annotate, file history, and change evolution (`jj evolog`) with Restore this version.
- **Move edits and commit selectively:** drag files or checked lines onto an existing mutable change. In Edit Diff, Commit Selected commits the checked working-copy lines and leaves the rest in place.
- **Split work:** select files, hunks, or line ranges and move them into a child, a sibling, or the working copy; split by review state; `jj split --tool jayjay` opens the same editor.
- **Conflicts:** a merge editor with per-conflict picks for either side, both, or the base, a Reset for each pick, a filter for what is still unresolved, a raw marker mode, one-click Use Ours and Use Theirs, and an explicit `jj resolve --tool` handoff.
- **Operations:** new, edit, describe, squash, split, rebase (including onto trunk), merge, parallelize, duplicate, absorb, revert, abandon, push, fetch, and undo from the operation log.
- **Workspaces:** create, switch in the current window or open in tabs, and forget workspaces; check out a pull request as a new workspace; the Repo Overview window shows every lane of mutable work and what needs attention.
- **Bookmarks and forges:** Bookmark Manager with remote sync state and cleanup; PR/MR links and CI status for GitHub, GitLab, Codeberg, and Cursor Origin; stacked PRs and MRs, including stacks on Tangled; an optional check that marks Pull when a remote changed.
- **AI commit messages** from Codex CLI, Claude CLI, or Apple Intelligence, in the order you choose.
- **Keyboard friendly:** a command palette that also runs raw `jj` commands and finds help topics, Tab focus cycling, and [shortcuts](https://jayjay.hewig.dev/guide.html#shortcuts) for everyday actions.
- **Integrations:** external editors and terminals, pinned and recent repositories, multiple windows, the Dock menu, the `jayjay` CLI launcher, and `jayjay config` for jj and Git diff and merge tool definitions.

See the [full feature guide](https://jayjay.hewig.dev/guide.html) for screenshots and workflows.

### Install

#### macOS

Requires **macOS 26 or later**.

```bash
brew install --cask jayjay
```

Or download the latest `.zip` from [GitHub Releases](https://github.com/hewigovens/jayjay/releases/latest), unzip it, and move JayJay to Applications. JayJay updates itself through Sparkle; choose **JayJay → Check for Updates** to check now.

**Beta builds:** set the update channel to **Beta** in **Settings → About**, then check for updates. To install a beta directly, download its `.zip` from its [pre-release page](https://github.com/hewigovens/jayjay/releases).

#### Linux

For x86_64 and aarch64. The installer picks the Debian package on apt-based systems and an AppImage elsewhere:

```bash
curl -fsSL https://jayjay.hewig.dev/install.sh | bash
```

Or download the AppImage from [GitHub Releases](https://github.com/hewigovens/jayjay/releases/latest). On Arch Linux, install [`jayjay-appimage` from AUR](https://aur.archlinux.org/packages/jayjay-appimage), for example with `yay -S jayjay-appimage`. The [guide](https://jayjay.hewig.dev/guide.html#gpui) covers installation, betas, and migration from the retired pacman repo.

#### Windows

Install JayJay and `jj` with WinGet, then open it with `jayjay-gpui`:

```powershell
winget install hewig.JayJay
```

Upgrade with `winget upgrade hewig.JayJay`. Or install the x64 build from the [Microsoft Store](https://apps.microsoft.com/detail/9pjrq1hg25vb) and launch it from the Start menu. To try beta builds, download the Windows x64 portable ZIP from [GitHub Releases](https://github.com/hewigovens/jayjay/releases), extract it, and run `jayjay-gpui.exe`; the portable ZIP has no automatic updater. Requires Windows 10 version 1903 or later, or Windows 11. The Store and ZIP versions need `jj` installed separately on PATH. Windows support is in beta.

### Agent skill

The [`jayjay` skill](skills/jayjay/SKILL.md) lets coding agents read and resolve your review notes, pre-mark straightforward files, and set JayJay up as jj's diff and merge tool. Install it with the [`skills`](https://github.com/vercel-labs/skills) CLI, or copy `skills/jayjay` into your agent's skills directory (such as `~/.claude/skills/jayjay`):

```bash
npx skills add hewigovens/jayjay --skill jayjay
```

It needs the `jayjay` command on `PATH`: on macOS choose **JayJay → Install Command Line Tool…**; the Linux installer sets it up.

### MCP server

For agents that connect over the Model Context Protocol, `jayjay mcp` serves the same review, workspace, and pull request import operations as tools over stdio. It also lists a repository's lanes of work, opens a repository in JayJay, sets its revset, selects a change, shows a file, reads the selection, and opens the Repo Overview, on every platform. On macOS, **Settings → Integrations → Coding Agents → MCP server → Copy Setup** copies the registration for Claude Code, Claude Desktop, Codex, or Antigravity; elsewhere, register it yourself:

```bash
claude mcp add --scope user jayjay -- jayjay mcp
```

### Claude Code plugin

The [`jayjay` plugin](plugins/jayjay) lists the jj workspaces a Claude Code session changed, grouped by repository, and opens them in JayJay. It needs JayJay 0.3.26-beta.1 or later. Install it in a session:

```
/plugin install jayjay --marketplace hewigovens/jayjay
```

### Feedback

Join the [JayJay Discord community](https://discord.gg/ekknRNkVrT) to ask questions, share workflows, and give feedback.

Found a bug or want a feature? [Open an issue](https://github.com/hewigovens/jayjay/issues/new) on GitHub.

### Build the app

Follow [Contributing](CONTRIBUTING.md#setup) to install prerequisites, then:

```bash
just run            # Build and launch the SwiftUI macOS app
just install-cli    # Install the jayjay launcher to ~/.local/bin
jayjay .            # Open the current repo
just gpui           # Build and launch the GPUI app
just gpui-appimage  # Build the Linux AppImage
```

## Web Diff and Review

[JayJay Diff](https://diff.hewig.dev) ([`web/diff`](web/diff)) opens public GitHub pull requests, individual pull-request commits, and branch comparisons. A Cloudflare Worker fetches GitHub metadata; the browser loads file contents and uses the shared review engine for diffs, review marks, and notes. Review state stays in the browser's IndexedDB, with optional GitHub Viewed sync for pull requests.

[`@jayjay/review-web`](web/review) is the reusable React review UI behind JayJay Diff. Hosts supply a typed async `ReviewBackend`; the optional local backend runs Rust through WASM in a worker and persists state in IndexedDB. The WASM adapter uses `jj-diff`, `jayjay-review`, and `jayjay-primitives` directly, without `jj-lib` or UniFFI. The package is consumed from source and is not published to a registry.

See the [review package](web/review/README.md) for integration, [browser test host](web/review-host/README.md) for WASM build and browser test setup, and [JayJay Diff](web/diff/README.md) for development and deployment.

## Rust Libraries

The Rust workspace keeps diff rendering, review state, and shared domain types independent of `jj-lib`.

| Crate | Role | `jj-lib`? |
| --- | --- | --- |
| [`jj-diff`](crates/jj-diff) | Standalone diff engine: histogram line diff, word diff, syntax highlighting, context collapse, side-by-side rows | No |
| `jayjay-primitives` | Shared jj-lib-free domain and review identity types | No |
| `jayjay-review` | Local review marks, notes, and reconciliation | No |
| `jayjay-markdown` | Safe Markdown-to-HTML renderer for rich previews | No |
| `jayjay-network` | Platform-neutral HTTP request handling with an optional blocking client | No |
| `jayjay-core` | App-facing repo operations, jj data access, mutations, and format projections | Yes |
| `jayjay-uniffi` | UniFFI bindings for the SwiftUI app and WASM consumers | Indirect |
| [`jj-diff-web`](web/review/wasm) | WASM bindings for the web review backend, built with wasm-bindgen | No |
| `jayjay-cli` | Thin app launcher; command-line subcommands are served by the bundled macOS app, or the GPUI app on Linux and Windows | No |

Rule of thumb: `jj-lib` belongs in `jayjay-core`. Diff rendering, review state, and shared domain types stay below that boundary so they can be reused without embedding jj's repo model.

```mermaid
flowchart LR
  swiftui["SwiftUI app (macOS)"] --> uniffi[jayjay-uniffi]
  uniffi --> core["jayjay-core (jj-lib)"]
  gpui["GPUI app (Linux, Windows)"] --> core
  cli[jayjay-cli]
  webdiff["JayJay Diff (web/diff)"] --> webreview["React review UI (web/review)"]
  webreview -. optional local backend .-> wasm["jj-diff-web (wasm-bindgen)"]

  subgraph portable [No jj-lib]
    review[jayjay-review]
    diff[jj-diff]
    primitives[jayjay-primitives]
    network[jayjay-network]
    markdown[jayjay-markdown]
  end

  wasm --> review
  wasm --> diff
  wasm --> primitives
  wasm --> markdown
  core --> review
  core --> network
  review --> diff
  review --> primitives
  cli --> primitives
  uniffi --> markdown
  gpui --> markdown

  classDef app fill:#E3F2FD,stroke:#1E88E5,color:#0D47A1;
  classDef ffi fill:#E8F5E9,stroke:#43A047,color:#1B5E20;
  classDef core fill:#FFF8E1,stroke:#FB8C00,color:#E65100;
  classDef lib fill:#ECEFF1,stroke:#546E7A,color:#263238;
  class swiftui,gpui,cli,webdiff app;
  class uniffi,wasm ffi;
  class core core;
  class review,diff,primitives,network,markdown,webreview lib;
```

Solid arrows show selected package dependencies. The dotted arrow shows the optional local WASM backend; hosts can instead supply their own `ReviewBackend`.

### `jj-diff`

[`jj-diff`](https://crates.io/crates/jj-diff) is the standalone diff engine behind JayJay, available on crates.io. It has **zero dependency on `jj-lib`**.

```toml
[dependencies]
jj-diff = "0.1.1"
```

```rust
use jj_diff::{collapse_context_with_mapping, compute_file_diff};

let diff = compute_file_diff("main.rs", &old_content, &new_content, false);
let collapsed = collapse_context_with_mapping(&diff);

for line in &collapsed.diff.lines {
    // render line.style and line.spans in your UI
}
```

Features:

- Histogram line diff via `similar`.
- Word-level highlighting within changed lines.
- tree-sitter syntax highlighting for common source formats.
- Context collapsing with display-to-full line index mapping.
- Side-by-side row building for two-column renderers.
- Placeholder detection for Git LFS, submodules, and binary content.

See [`crates/jj-diff/README.md`](crates/jj-diff/README.md) for the full API.

## Architecture

[![JayJay Source City showing the SwiftUI and GPUI shells around the shared Rust core](docs/imgs/source-city.png)](https://jayjay.hewig.dev/source-city.html)

Each tower represents one source file, with one floor per 50 lines. Arcs point from a component to the ones it depends on. Click the map to explore it file by file.

## Docs

- [User Guide](https://jayjay.hewig.dev/guide.html) - shipped features and workflows (`docs/guide.html`).
- [Keyboard Shortcuts](https://jayjay.hewig.dev/guide.html#shortcuts) - every shortcut, grouped by area; Cmd+/ opens a quick reference in the app.
- [Issues](https://github.com/hewigovens/jayjay/issues) - planned work and known gaps.
- [Contributing](CONTRIBUTING.md) - setup, development checks, testing, and pull request policy.
- [Agent instructions](AGENTS.md) - repository constraints and focused engineering guides.
- [DeepWiki](https://deepwiki.com/hewigovens/jayjay) - indexed codebase reference.
- [FAQ](https://jayjay.hewig.dev/#faq) - install, licensing, platform support, and common feature questions.
- [Blog](https://jayjay.hewig.dev/blog/) - notes on Jujutsu, collaboration, and the tools around them.

## License

- **Rust crates** (`crates/`): [Apache-2.0](crates/LICENSE)
- **Web review package** (`web/review/`): [Apache-2.0](web/review/LICENSE), except its MIT-licensed [Seti font](web/review/src/fonts/Seti.LICENSE)
- **Apps and everything else** (`shell/`, docs, packaging): [BSL 1.1](LICENSE) - free to use, modify, and redistribute; paid app store distribution requires permission. Converts to Apache-2.0 on 2030-03-23.
