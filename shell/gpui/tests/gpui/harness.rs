use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gpui::{
    AnyWindowHandle, Entity, Focusable, Global, InputEvent, KeyUpEvent, Keystroke, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, TouchPhase, VisualTestContext, point, px,
};
use jayjay_core::ChangeInfo;
use jayjay_gpui::app::actions::ZoomIn;
use jayjay_gpui::app::config::{AppConfig, AppConfigStore};
use jayjay_gpui::app::rating_prompt::{RatingPromptState, RatingPromptStore};
use jayjay_gpui::app::theme::Theme;
use jayjay_gpui::repo::view_model::RepoViewModel;
use jayjay_gpui::repo::{RepoTabs, RepoWindow};
use jj_test::{LinearFixture, run_git, run_jj_in};

/// Windows open asynchronously, so the newest one exists only after the app has parked.
pub(crate) fn opened_window(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.run_until_parked();
    cx.windows().last().copied().expect("an opened window")
}

pub(crate) fn settle(cx: &mut TestAppContext) {
    for _ in 0..8 {
        cx.run_until_parked();
        cx.executor().run_until_parked();
    }
}

pub(crate) fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle_visual(cx);
}

/// The slide-out timer fires on the test clock even at zero duration, so advance it before asserting on what is mounted.
pub(crate) fn settle_slide(cx: &mut VisualTestContext) {
    settle_visual(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1));
    settle_visual(cx);
}

pub(crate) fn settle_visual(cx: &mut VisualTestContext) {
    for _ in 0..8 {
        cx.run_until_parked();
        cx.cx.run_until_parked();
        cx.cx.executor().run_until_parked();
    }
}

pub(crate) fn drag_between(
    cx: &mut VisualTestContext,
    source_selector: &'static str,
    target_selector: &'static str,
) {
    let source = cx
        .debug_bounds(source_selector)
        .unwrap_or_else(|| panic!("missing drag source {source_selector}"));
    let target = cx
        .debug_bounds(target_selector)
        .unwrap_or_else(|| panic!("missing drop target {target_selector}"));
    cx.simulate_mouse_down(source.center(), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(target.center(), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(target.center(), MouseButton::Left, Modifiers::default());
    settle_visual(cx);
}

pub(crate) fn drag_handle(cx: &mut VisualTestContext, handle: &'static str, dx: f32) {
    let start = cx.debug_bounds(handle).expect(handle).center();
    let end = point(start.x + px(dx), start.y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    settle_visual(cx);
}

pub(crate) fn scroll_wheel(cx: &mut VisualTestContext, position: Point<Pixels>, dy: Pixels) {
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), dy)),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    settle_visual(cx);
}

pub(crate) fn scrollable_merge_side(offset: i32) -> String {
    let block = |name: &str, start: i32, count: i32| {
        (0..count)
            .map(|line| format!("    let {name}_{line} = {};\n", start + line))
            .collect::<String>()
    };
    format!(
        "fn first() {{\n{}}}\n\nfn stable() {{\n{}}}\n\nfn second() {{\n{}}}\n",
        block("first", offset, 8),
        block("stable", 0, 60),
        block("second", offset * 10, 8),
    )
}

pub(crate) fn pane_width(cx: &mut VisualTestContext, selector: &'static str) -> f32 {
    f32::from(cx.debug_bounds(selector).expect(selector).size.width)
}

pub(crate) fn rendered_height(cx: &mut VisualTestContext, selector: &'static str) -> Pixels {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("rendered {selector}"))
        .size
        .height
}

pub(crate) fn zoom_to_max(cx: &mut VisualTestContext) {
    cx.cx.update(|cx| {
        jayjay_gpui::app::menus::install(cx);
        for _ in 0..12 {
            cx.dispatch_action(&ZoomIn);
        }
    });
    settle_visual(cx);
}

pub(crate) fn create_tracked_bookmark(fixture: &LinearFixture, name: &str) -> tempfile::TempDir {
    let remote = tempfile::tempdir().expect("create remote directory");
    run_git(remote.path(), &["init", "--bare", "origin.git"]);
    let origin = remote.path().join("origin.git");
    run_git(
        &fixture.path,
        &[
            "remote",
            "add",
            "origin",
            origin.to_str().expect("origin path utf-8"),
        ],
    );
    run_jj_in(&fixture.path, &["bookmark", "create", name, "-r", "main"]);
    run_jj_in(
        &fixture.path,
        &["git", "push", "--bookmark", name, "--remote", "origin"],
    );
    remote
}

/// Two concurrent `bookmark set` operations onto sibling commits leave `name` with both targets (`name??`).
pub(crate) fn create_conflicted_bookmark(fixture: &LinearFixture, name: &str) {
    let path = &fixture.path;
    run_jj_in(
        path,
        &["new", "--no-edit", "-m", "side", "subject(\"initial\")"],
    );
    run_jj_in(
        path,
        &["bookmark", "create", name, "-r", "subject(\"initial\")"],
    );
    let base_op = run_jj_in(
        path,
        &["op", "log", "--no-graph", "--limit", "1", "-T", "id"],
    );
    let base_op = String::from_utf8(base_op.stdout).expect("utf-8 op id");
    run_jj_in(path, &["bookmark", "set", name, "-r", "subject(\"side\")"]);
    run_jj_in(
        path,
        &[
            "--at-op",
            base_op.trim(),
            "bookmark",
            "set",
            name,
            "-r",
            "main",
        ],
    );
    run_jj_in(path, &["st"]);
}

/// The last URL handed to the app's opener; links go through `app::links`, not GPUI's platform opener.
struct OpenedUrl(Arc<Mutex<Option<String>>>);

impl Global for OpenedUrl {}

pub(crate) fn opened_url(cx: &mut TestAppContext) -> Option<String> {
    cx.run_until_parked();
    cx.update(|cx| {
        cx.global::<OpenedUrl>()
            .0
            .lock()
            .expect("opened URL lock")
            .clone()
    })
}

pub(crate) fn install_test_globals(cx: &mut TestAppContext) {
    jayjay_core::use_system_keychain(false);
    cx.update(|cx| {
        cx.bind_keys(jayjay_gpui::app::actions::app_key_bindings(
            &Default::default(),
            cx,
        ));
        let mut config = AppConfig::default();
        config.onboarding.completed = true;
        cx.set_global(AppConfigStore::new_ephemeral(config));
        cx.set_global(RatingPromptStore::in_memory(RatingPromptState {
            dismissed: true,
            ..RatingPromptState::default()
        }));
        cx.set_global(Theme::light());
        cx.set_reduce_motion(true);
        let opened = Arc::new(Mutex::new(None));
        cx.set_global(OpenedUrl(opened.clone()));
        jayjay_gpui::app::links::install_url_opener(cx, move |url| {
            *opened.lock().expect("opened URL lock") = Some(url.to_owned());
            true
        });
        jayjay_gpui::app::repositories::install_in_memory(cx);
        jayjay_gpui::app::recent_revsets::install_in_memory(cx);
        jayjay_gpui::app::fetch_times::install_in_memory(cx);
        // Hermetic review store: no reads or writes of the real review_store.json.
        jayjay_gpui::repo::window::install_in_memory_review_store(cx);
        jayjay_gpui::windows::settings::install_flock_store(
            cx,
            std::env::temp_dir().join("jayjay-gpui-tests-without-flock/flock.json"),
        );
    });
    suppress_fs_watcher(cx);
}

/// Keep the real `notify` FSEvents thread out of `RepoWindow`s; it would trip the deterministic GPUI test scheduler.
pub(crate) fn suppress_fs_watcher(cx: &mut TestAppContext) {
    cx.update(jayjay_gpui::app::fs_watcher::suppress_for_tests);
}

pub(crate) fn load_selected_change_files(view: &Entity<RepoWindow>, cx: &mut VisualTestContext) {
    view.update_in(cx, |view, _, cx| {
        let selected = view.view_model().read(cx).selected;
        if let Some(ix) = selected {
            view.view_model()
                .update(cx, |vm, cx| vm.select_change(ix, cx));
        }
    });
}

pub(crate) fn open_fixture<'a>(
    fixture: &LinearFixture,
    cx: &'a mut TestAppContext,
) -> (Entity<RepoWindow>, &'a mut VisualTestContext) {
    open_repo(fixture.path.clone(), cx)
}

pub(crate) fn open_repo(
    path: std::path::PathBuf,
    cx: &mut TestAppContext,
) -> (Entity<RepoWindow>, &mut VisualTestContext) {
    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(path, cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    (view, cx)
}

pub(crate) fn change_with_subject(
    view: &Entity<RepoWindow>,
    cx: &VisualTestContext,
    subject: &str,
) -> ChangeInfo {
    view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .find(|change| change.description.trim() == subject)
            .unwrap_or_else(|| panic!("missing {subject} change"))
            .clone()
    })
}

pub(crate) fn bookmarks_on(
    view: &Entity<RepoWindow>,
    cx: &VisualTestContext,
    commit_id: &str,
) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .find(|change| change.commit_id.id == commit_id)
            .unwrap_or_else(|| panic!("missing change with commit id {commit_id}"))
            .bookmarks
            .clone()
    })
}

pub(crate) fn select_file(
    view: &Entity<RepoWindow>,
    path: &str,
    cx: &mut VisualTestContext,
) -> usize {
    let ix = view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .files
            .as_ref()
            .expect("files loaded")
            .iter()
            .position(|hunk| hunk.path == path)
            .unwrap_or_else(|| panic!("file '{path}' present"))
    });
    view.update_in(cx, |view, _, cx| view.select_file(ix, cx));
    settle_visual(cx);
    ix
}

pub(crate) fn selector(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

/// The app attaches every repo window it opens; `add_window_view` does not.
pub(crate) fn open_focused<'a>(
    fixture: &LinearFixture,
    cx: &'a mut TestAppContext,
) -> (Entity<RepoWindow>, &'a mut VisualTestContext) {
    let (view, cx) = open_fixture(fixture, cx);
    view.update_in(cx, |view, window, cx| view.attach_to_window(window, cx));
    (view, cx)
}

pub(crate) fn focus_view(view: &Entity<RepoWindow>, cx: &mut VisualTestContext) {
    view.update_in(cx, |view, window, cx| {
        view.focus_handle(cx).focus(window, cx)
    });
}

pub(crate) fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    settle_visual(cx);
}

/// Presses and releases `key`; `keys` sends no release, so gpui never turns it into a click.
pub(crate) fn press(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
    });
    settle_visual(cx);
}

pub(crate) fn menu_shows(cx: &mut VisualTestContext, label: &str) -> bool {
    cx.debug_bounds(selector(format!("context-menu-{label}")))
        .is_some()
}

pub(crate) fn selected_commit_id(view: &Entity<RepoWindow>, cx: &VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .selected_change()
            .unwrap()
            .commit_id
            .id
            .clone()
    })
}

pub(crate) fn clipboard_text(cx: &mut VisualTestContext) -> Option<String> {
    cx.cx.read_from_clipboard().and_then(|item| item.text())
}

pub(crate) fn add_workspace(fixture: &LinearFixture, name: &str) -> PathBuf {
    let dest = fixture.path.parent().expect("fixture parent").join(name);
    run_jj_in(
        &fixture.path,
        &[
            "workspace",
            "add",
            "--name",
            name,
            dest.to_str().expect("workspace path UTF-8"),
        ],
    );
    dest
}

pub(crate) fn current_workspace(view: &Entity<RepoWindow>, cx: &VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .graph
            .workspaces
            .iter()
            .find(|workspace| workspace.is_current)
            .expect("current workspace")
            .name
            .clone()
    })
}

pub(crate) fn other_repo_window(
    view: &Entity<RepoWindow>,
    cx: &VisualTestContext,
) -> Entity<RepoWindow> {
    repo_views(&cx.cx)
        .into_iter()
        .find(|entity| entity != view)
        .expect("second repo window")
}

pub(crate) fn is_repo_window(window: &AnyWindowHandle) -> bool {
    window.downcast::<RepoTabs>().is_some() || window.downcast::<RepoWindow>().is_some()
}

/// Every repository view: the tabs of each tabbed window, and each view that is its window's root.
pub(crate) fn repo_views(cx: &TestAppContext) -> Vec<Entity<RepoWindow>> {
    cx.windows()
        .into_iter()
        .flat_map(|window| {
            if let Some(tabs) = window.downcast::<RepoTabs>() {
                tabs.read_with(cx, |tabs, _| tabs.tabs().to_vec())
                    .unwrap_or_default()
            } else {
                window
                    .downcast::<RepoWindow>()
                    .and_then(|window| window.entity(cx).ok())
                    .into_iter()
                    .collect()
            }
        })
        .collect()
}

pub(crate) fn repo_window_count(cx: &VisualTestContext) -> usize {
    cx.cx
        .windows()
        .iter()
        .filter(|window| is_repo_window(window))
        .count()
}

/// Whether the view model ever notified in a state where `holds`, so a transient blank is caught too.
pub(crate) fn ever(
    vm: &Entity<RepoViewModel>,
    cx: &mut TestAppContext,
    holds: impl Fn(&RepoViewModel) -> bool + 'static,
) -> Rc<Cell<bool>> {
    let seen = Rc::new(Cell::new(false));
    cx.update(|cx| {
        let seen = seen.clone();
        cx.observe(vm, move |vm, cx| {
            if holds(vm.read(cx)) {
                seen.set(true);
            }
        })
        .detach();
    });
    seen
}

/// Starts the sheet's commit without running the executor, so the test acts while it is in flight.
pub(crate) fn start_sheet_commit(cx: &mut VisualTestContext) {
    let position = cx
        .debug_bounds("text-modal-commit")
        .expect("sheet commit")
        .center();
    cx.update(|window, cx| {
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
    });
}

/// Two lanes off `main`: the working copy `billing: wip`, and `search: normalize` under `search: rank`.
pub(crate) fn fixture_with_lanes() -> LinearFixture {
    let fixture = LinearFixture::build();
    for (key, value) in [
        ("revset-aliases.'trunk()'", "main"),
        ("revset-aliases.'immutable_heads()'", "main"),
    ] {
        run_jj_in(&fixture.path, &["config", "set", "--repo", key, value]);
    }
    run_jj_in(&fixture.path, &["describe", "-m", "billing: wip"]);
    run_jj_in(&fixture.path, &["new", "-m", "search: normalize", "main"]);
    run_jj_in(&fixture.path, &["new", "-m", "search: rank"]);
    run_jj_in(&fixture.path, &["edit", "subject(\"billing: wip\")"]);
    fixture
}
