# GPUI Shell Guide

Load this file before changing the GPUI shell's layout, state ownership, globals, caches, or rendering conventions. Crate boundaries live in [Architecture Guide](architecture.md); review marks and notes in [Review State Guide](review-state.md). Cross-shell user-visible gaps are listed in [Platform Differences and Remaining Gaps](shell-parity.md) and refreshed at release.

`shell/gpui` is the Linux and Windows product shell. Linux ships AppImage and Debian packages; Windows ships Store packages and portable ZIPs. Keep fixtures and path handling portable across both platforms. The shell builds on macOS for development, but the shipped macOS product remains SwiftUI and GPUI macOS integrations are not a parity target. GPUI links the Rust crates directly — no UniFFI, no Swift. Its Cargo package version is synchronized with the SwiftUI release version by `just set-version`.

## File Layout

```text
shell/gpui/src/
├── app/           process-level: actions, TOML AppConfig store, Theme, native menus,
│                  fs_watcher/ (notify-based repo watcher), telemetry, editor/terminal launchers
├── startup/       Clap launcher arguments, typed GUI launch requests, shared CLI dispatch,
│                  and Linux process detachment; help/version/config/review exit before GPUI init
│                  (app/runtime.rs initializes GPUI; app/startup_window.rs opens the initial window)
├── diff/          pure view components: diff_view/ (unified + side-by-side, find bar, wrap_cache,
│                  rows/ shared row model with inline note rows, gutter_mouse, edit_selection,
│                  note banners), file_column/ (flat + tree list, tree_cache), line/ (gutter,
│                  note_row), selection (text + gutter line-range), annotate, image/svg/markdown
│                  rich previews (media_diff, markdown_diff)
├── platform/      cfg-gated macos.rs, linux.rs, windows.rs, and non_macos.rs seam: MOD_KEY,
│                  toolbar insets, menu-bar strategy (native vs in-window), URL opening,
│                  reveal-in-file-manager, Win32 system menu
├── merge_editor/  conflict hunks, sources, and synced scrolling shared by the repo window's conflict
│                  editor and external_tool/
├── repo/          the main repo window feature
│   ├── tabs/          RepoTabs: the window root holding one RepoWindow per tab, and the tab strip
│   ├── toolbar/       top toolbar and grouped-capsule buttons
│   ├── view_model/    RepoViewModel: domain state, loaders (incl. review_notes reconciliation),
│   │                  mutations (incl. abandon_selected_diff_lines), tasks
│   └── window/        RepoWindow view: render, actions, sidebar, DAG, detail, review, status bar,
│                      operation_log/ (trailing pane), context_menu, app_menu,
│                      gutter_menu/note_menu/note_composer (review-note + abandon-lines UI);
│                      diff_stack/ (every file's diff in one scrolling list: block layout, scroll
│                      anchoring, per-file wrap caches)
├── ui/            reusable widgets: overlay/ (dimmed layer + card + text prompt), text_area/,
│                  input/, avatar/ (+cache), popup_menu, button_group, form, dropdown, segmented,
│                  search_field, scrollbar (uniform-list + free-form ScrollHandle variants),
│                  clipped_rows (equal-height rows culled by the enclosing clip, for row lists
│                  inside an outer scroll)
└── windows/       secondary GPUI windows: settings/, onboarding/, bookmark_manager,
                   command_palette/, file_history — each opened via a static `open…` function;
                   evolog/ is the exception, a view the history inspector
                   (repo/window/operation_log/inspector.rs) hosts
```

## Conventions

- **State ownership** mirrors the SwiftUI split: `RepoWindow` (`repo/window/view.rs`) owns UI state — focus, pane/layout, find, diff text selection + gutter line selection (mutually exclusive), scroll handles, toasts, commit-box `TextArea`s, the text-modal overlay (edit description / create bookmark / note composer), cache slots, the fs watcher, and the shared review-store handle. `RepoViewModel` (`repo/view_model/`) owns domain state — `Arc<Repo>`, graph data, selection, loaded diffs (with retained old/new content for diff-edit mappings), reconciled review notes, compare state, loading flags. Input flows window → `vm.update(cx, …)` → `jayjay_core::Repo`.
- **Async** is centralized in `view_model/tasks.rs` (`background_update`, `repo_write_task`, `core_result_task`): heavy jj work on `cx.background_spawn`, re-entry via `this.update`, with per-section generation counters (`change_gen`, `diff_gen`, `pr_gen`, `refresh_gen`, `review_notes_gen`) dropping stale results.
- **Theme** (`app/theme/`): every color is derived in `derive.rs` from a `jayjay_core::ThemeSeed` (background, foreground, accent, and a few status hues) plus core's `DiffThemeColors` and `RepoColors`, which the SwiftUI shell reads too. A new color gets a derivation rule or a core palette field, never a literal in the shell.
- **Typography**: size text, padding, gaps, icons, and control dimensions with `ui_size(base)` (`app/theme.rs`), a rem value; `theme_for_window` sets the window rem size from the configured font size, so zoom scales the whole layout. Keep literal `px` only for hairline borders and platform-fixed geometry such as window-control insets. Use `Theme::scaled_font_size` for pixel math (line heights, control heights). Code text (diffs, editors, identifiers, revsets) sets family and size together with `CodeText::code_text(base)` from `app::fonts`, and code pixel math uses `Theme::code_font_size`, so code typography stays separable from interface text. Monospaced interface metadata such as settings paths and versions uses `.code_font().text_size(ui_size(base))`; a monospace family alone does not make it code content. A literal `px` size ignores the user's zoom.
- **Globals** (the only ones): `Theme`, `AppConfigStore` (TOML config), `repositories::StoreHandle` (the shared Rust-backed project pins), `ReviewStoreHandle` (process-wide review store — mutate only through `window/review.rs::mutate`), `links::UrlOpener` (the injectable URL boundary every link and the feedback prompt go through, defaulting to `platform::open_url`, which runs the system handler with stdio detached), `FlockStoreSource` (the Flock store path; tests install one through `settings::install_flock_store`), `SharedLogo` (`ui/logo.rs`), `RatingPromptStore` (`app/rating_prompt/store.rs`), `RecentRevsetsHandle` (`app/recent_revsets.rs`), `FetchTimesHandle` (`app/fetch_times.rs`), `WorkspaceDrafts` (`repo/window/workspace_drafts.rs`), `OpeningRepoWindows` (`repo/window/open.rs`, repo windows still being created), `OpenRepoTabs` (`repo/tabs/registry.rs`, the tabbed repository windows), `Control` (`app/control.rs`, the server that answers app control requests), `MenuHosts` (`ui/primitives/tooltip.rs`, the window types whose open menu hides help tags), and the test-only `WatcherSuppressed`. Component tests install ephemeral config, light theme, in-memory pin/review stores, and a suppressed watcher through `crate::harness::install_test_globals` (`shell/gpui/tests/gpui/harness.rs`); the GPUI harness installs a recording opener through `links::install_url_opener` and tests read it back with `harness::opened_url`.
- **Opening windows**: every window opens through `open_window` (`app/window.rs`), or `open_window_task` when the caller reacts to a failed open; they own the theme and appearance observers. `build` returns the root view and `opened` runs with it in its window (focus, close hooks). Window creation is asynchronous: the window exists only once the task has run, so nothing may look it up in the same tick, and a dropped task cancels it. Dialog-style windows take their options from `centered_window_options`, and `find_window::<V>` finds one that is already open. Repo windows go through `open_repo_window`, whose `OpeningRepoWindows` registry lets a repeated open, a reveal, or a workspace switch to the same path join the pending window instead of creating a second one. A repository window's root is `RepoTabs` (`repo/tabs/`), which holds one `RepoWindow` per tab and renders the active one; `open_repo_window` adds a tab to the frontmost window when `layout.repo_tabs` is on (off by default). The active `RepoWindow` draws the tab strip as its own title row, so its overlays cover it. Never look a repository view up through `cx.windows()`: a window's root cannot be read during that window's own update. Use `repo_views` or `RepoWindow::in_window`, and send tab changes from a tab's own handlers through `RepoTabs::defer`. Tests still mount a bare `RepoWindow` as a window root; `tests/gpui/repo_tabs.rs` turns `repo_tabs` on and covers the tabbed window. Tests take a newly opened window with `harness::opened_window`, which parks first.
- **`ui/` boundary**: outside tests, code in `ui/` imports only the theme and fonts from `app/`, and never `repo/`, `windows/`, `diff/`, `merge_editor/`, or `external_tool/`. A widget that needs a feature's types or view lives with that feature; otherwise it takes callbacks. A window whose root draws its own menu implements `MenuHost` and calls `register_menu_host` while it is built, so help tags stay hidden under the menu.
- **Controls**: build buttons, chips, and badges from `ui/primitives` (ref chips from `repo/window/ref_chips.rs`) instead of styling a `div` in the feature. Settings-style rows come from `ui/form.rs`, choices from `ui/segmented.rs` and `ui/dropdown.rs`; these take callbacks and never read `AppConfig`, which stays in the feature (`windows/settings/dropdown_field.rs`). `.enabled(condition, |control| …)` attaches handlers or dims the control, and `.on_activate(…)` makes it a tab stop that answers click, Enter, and Space. Test those keys with `harness::press`, which also sends the release that gpui turns into a click.
- **Cached repository panes** redraw independently on scroll. State changes that affect pane content must notify `RepoWindow`, invalidate the child view or keyed state that owns the content, or refresh the window. Store writes from another process need explicit invalidation.
- **Render caches** live in `Rc<RefCell<…>>` slots so re-renders reuse work: `DiffWrapCache` (wrapped lines keyed on `Arc<FileDiff>` identity + columns, plus the interleaved note-row list keyed additionally on a notes fingerprint that changes on both in-process mutations and external store reloads), `FileTreeCache` (virtual list, pending scroll targets and flattened tree keyed on hunks identity + visibility + collapsed dirs), and the VM's `diff_cache`. Canvas prepaint writes panel bounds into `Rc<Cell<…>>` slots that mouse handlers read. Anything mapping a display line to a uniform_list item index must go through `row_index_for_line` — note rows shift row indices past their line indices.
- **FS watcher** (`app/fs_watcher/`): notify events are classified into op-heads vs working-copy changes, debounced (1s/2s), relevance-filtered through `has_unignored_working_copy_paths`, and delivered over a flume channel into `vm.handle_working_copy_change`.
- **Dependencies**: `gpui` and `gpui_platform` come from crates.io at one release version (`"X.Y.Z"`, never a git commit); bump them with [Bumping gpui](#bumping-gpui). Crates built against a different gpui version or a git source have incompatible types, so third-party gpui component libraries that do not track the same release cannot be added as dependencies; vendor the specific behavior into `ui/` instead.

## Bumping gpui

1. Read the release's breaking changes, and compare the channel in gpui's `rust-toolchain.toml` with ours. When gpui needs a newer compiler, raise `channel` in the root `rust-toolchain.toml` and `rust-version` in the root `Cargo.toml` together first; CI fails when the two differ. The `README.md` badge repeats the number and is edited by hand.
2. Set both entries under `[workspace.dependencies]` to the new version and run `cargo update -p gpui -p gpui_platform`. A release younger than `global-min-publish-age` (`.cargo/config.toml`) fails to resolve; wait it out, or ask before bypassing with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`.
3. Run `just test-gpui`, then `just test-linux -p jayjay-gpui`, since the Linux platform crates never compile on macOS. Windows is covered by pull-request CI.

## Rendering Tips

- Row-like controls should usually set `.w_full()` before centering content; `justify_center()` only centers within the element's own width.
