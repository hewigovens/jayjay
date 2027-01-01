# JayJay for Rex

Browse jj workspaces and review diffs from a Rex terminal. The package includes the shared `jayjay-review` helper. Opening a workspace or a review note in JayJay requires the desktop app. Browsing workspaces, reviewing diffs and opening terminals work without it.

## Install

Install `jj` and Rex on the Mac running the session. The dashboard and diff panes require the Lua Block SDK in Rex Server 1.1 (tested on macOS with 1.1.0-preview.2). Rex 1.0 gets the three palette actions below.

From a JayJay checkout with Rust and just installed, run:

```sh
just install-rex
rex config reload
```

Choose `darwin-arm64` for Apple silicon or `darwin-x64` for Intel. For a prebuilt archive, verify the SHA-256 checksum, extract the archive and run `bash install.sh` inside the extracted directory. Then run `rex config reload` on that server. No Rust toolchain is needed.

The installer checks the helper, installs into `plugins/jayjay/` beside Rex’s `init.lua`, adds the setup line once and runs `rex config check`. It uses `REX_CONFIG` or the default `$XDG_CONFIG_HOME/rex/init.lua` (normally `~/.config/rex/init.lua`). Use an absolute `REX_CONFIG` for a custom config, including when starting the server. If upgrading from the single-file plugin, remove the old `require("jayjay")` and any separate registration of `org.jayjay.review.diff` first.

Run the same installer to update. Keep custom settings in the server’s config because updates replace the managed plugin directory. To uninstall, remove the setup call and the installed `plugins/jayjay/` directory, then reload Rex.

## Review a workspace

In a terminal inside a jj workspace, press **Option+Command+J** or choose **JayJay: Workspace Dashboard** from the palette. The dashboard covers repositories found in local terminal panes of this session. It refreshes every 30 seconds. A blue ● means a write in the last 12 hours and an amber ! means a conflict. File counts and diffs reflect the last recorded jj snapshot. The plugin does not snapshot disk edits when you browse.

| Key | Dashboard action |
| --- | --- |
| ↑ / ↓ or k / j | Select a workspace |
| d | Open or reuse a diff pane on the right |
| Shift+D | Open a separate full-width diff tab |
| Enter | Show the workspace in JayJay |
| t | Open a terminal tab in the workspace |
| n | Create a sibling from `trunk()` and open a terminal there |
| r | Refresh now |

In the diff, press `f` to toggle files, Tab to switch focus, then ↑ / ↓ and Enter to open a file. Use `[` and `]` to step through files, `s` to switch between unified and split views, arrows to scroll, and `r` to reload the snapshot. Files load individually from the same recorded commit until a refresh. Skip unsupported files with `]`. Text diffs are limited to 500,000 bytes across both sides.

Esc returns to the dashboard, then the originating pane. A split stays open and a separate preview tab closes. Press `q` to close just the focused JayJay pane.

## Configure

Replace the installer’s `require("plugins.jayjay").setup()` line to customize these defaults:

```lua
require("plugins.jayjay").setup({
  shortcut = "alt+cmd+j",
  diff = { placement = "right", sidebar = "auto" },
})
```

Set `shortcut = false` for palette-only access or supply a Rex shortcut string. Placement `"tab"` swaps the actions of `d` and Shift+D. Sidebar `"auto"` opens at 96 columns in unified view and 130 in split view. Use `"show"` or `"hide"` to override it. Set `helper` to an absolute binary path to override the bundled helper.

## Palette actions

- **JayJay: Session Workspaces…** lists sibling workspaces, prioritizing recent writes. Pick one to show it in JayJay.
- **jj: Open Workspace…** opens a terminal in a workspace or creates one from `trunk()`.
- **JayJay: Review Notes…** lists notes on the working-copy change and opens the selected file in JayJay.

## Package

Run `just package-rex` on macOS to write the native archive and SHA-256 checksum to `build/rex/`. To build both architectures, install the Rust targets and run:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
just package-rex aarch64-apple-darwin
just package-rex x86_64-apple-darwin
(cd build/rex && shasum -a 256 -c *.sha256)
```

Both packages contain the same Lua modules and the matching build of `jayjay-review`. The Rex build includes the recorded diff and review commands and omits the live editor server. For example, `jayjay-review diff --files` corresponds to `jayjay review diff --files`. Packaging locally does not sign the helper with a Developer ID or notarize the archive.
