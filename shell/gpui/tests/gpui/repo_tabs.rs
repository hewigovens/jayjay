use std::path::PathBuf;

use crate::harness::{
    add_workspace, click, install_test_globals, keys, menu_shows, opened_window, repo_window_count,
    selector, settle, settle_slide, settle_visual,
};
use gpui::{
    Entity, Modifiers, MouseButton, TestAppContext, VisualContext, VisualTestContext, WindowHandle,
    point, px, size,
};
use jayjay_core::repositories::normalize_repository_path;
use jayjay_gpui::app::config;
use jayjay_gpui::repo::{RepoTabs, RepoWindow, open_repo_window};
use jayjay_gpui::windows::command_palette::CommandPalette;
use jayjay_gpui::windows::repo_list::RepoListWindow;
use jj_test::{LinearFixture, run_jj_in};

const MOD: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "ctrl"
};
const DIGIT_MOD: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "alt"
};

fn fixtures<const N: usize>() -> [LinearFixture; N] {
    std::array::from_fn(|_| LinearFixture::build())
}

fn open_tabs(
    fixtures: &[LinearFixture],
    cx: &mut TestAppContext,
) -> (WindowHandle<RepoTabs>, VisualTestContext) {
    install_test_globals(cx);
    cx.update(|cx| config::update(cx, |config| config.layout.repo_tabs = true));
    for fixture in fixtures {
        cx.update(|cx| open_repo_window(fixture.path.clone(), cx));
        settle(cx);
    }
    let window = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<RepoTabs>())
        .expect("tabbed repository window");
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    settle_visual(&mut visual);
    (window, visual)
}

fn open_paths(window: WindowHandle<RepoTabs>, cx: &VisualTestContext) -> Vec<PathBuf> {
    window
        .read_with(&cx.cx, |tabs, cx| {
            tabs.tabs()
                .iter()
                .map(|tab| tab.read(cx).repo_path(cx))
                .collect()
        })
        .expect("tabbed repository window")
}

fn active_path(window: WindowHandle<RepoTabs>, cx: &VisualTestContext) -> PathBuf {
    window
        .read_with(&cx.cx, |tabs, cx| tabs.active_tab().read(cx).repo_path(cx))
        .expect("tabbed repository window")
}

fn active_tab(window: WindowHandle<RepoTabs>, cx: &VisualTestContext) -> Entity<RepoWindow> {
    window
        .read_with(&cx.cx, |tabs, _| tabs.active_tab().clone())
        .expect("tabbed repository window")
}

fn root(fixture: &LinearFixture) -> PathBuf {
    normalize_repository_path(&fixture.path)
}

fn tab_menu(cx: &mut VisualTestContext, tab: &'static str, item: String) {
    let tab = cx.debug_bounds(tab).expect("repository tab");
    cx.simulate_mouse_down(tab.center(), MouseButton::Right, Modifiers::default());
    settle_visual(cx);
    click(cx, selector(format!("context-menu-{item}")));
}

#[gpui::test]
fn repositories_open_as_tabs_of_one_window(cx: &mut TestAppContext) {
    let repos @ [first, second] = &fixtures();
    let (window, mut cx) = open_tabs(repos, cx);
    let cx = &mut cx;

    assert_eq!(repo_window_count(cx), 1);
    assert_eq!(open_paths(window, cx), [root(first), root(second)]);
    assert_eq!(active_path(window, cx), root(second));
    assert!(cx.debug_bounds("repo-tab-close-1").is_some());

    click(cx, "repo-tab-0");
    assert_eq!(active_path(window, cx), root(first));

    cx.cx.update(|cx| open_repo_window(second.path.clone(), cx));
    settle_visual(cx);
    assert_eq!(
        open_paths(window, cx).len(),
        2,
        "an open repository keeps its tab"
    );
    assert_eq!(active_path(window, cx), root(second));
}

#[gpui::test]
fn tab_shortcuts_switch_close_and_reopen(cx: &mut TestAppContext) {
    let repos @ [first, second, third] = &fixtures();
    let (window, mut cx) = open_tabs(repos, cx);
    let cx = &mut cx;

    keys(cx, "ctrl-tab");
    assert_eq!(
        active_path(window, cx),
        root(first),
        "next wraps to the first tab"
    );
    keys(cx, "ctrl-shift-tab");
    assert_eq!(active_path(window, cx), root(third));
    keys(cx, &format!("{DIGIT_MOD}-2"));
    assert_eq!(active_path(window, cx), root(second));

    keys(cx, &format!("{MOD}-w"));
    assert_eq!(open_paths(window, cx), [root(first), root(third)]);
    assert_eq!(active_path(window, cx), root(third));

    keys(cx, &format!("{MOD}-shift-t"));
    assert_eq!(open_paths(window, cx).len(), 3);
    assert_eq!(active_path(window, cx), root(second));
}

#[gpui::test]
fn reopening_a_closed_tab_shows_the_window_that_has_it_now(cx: &mut TestAppContext) {
    let repos @ [first, second] = &fixtures();
    let (window, mut cx) = open_tabs(repos, cx);
    let cx = &mut cx;
    keys(cx, &format!("{MOD}-w"));
    cx.cx
        .update(|cx| config::update(cx, |config| config.layout.repo_tabs = false));
    cx.cx.update(|cx| open_repo_window(second.path.clone(), cx));
    settle(&mut cx.cx);
    assert_eq!(repo_window_count(cx), 2);

    keys(cx, &format!("{MOD}-shift-t"));
    settle(&mut cx.cx);

    assert_eq!(open_paths(window, cx), [root(first)]);
    assert_eq!(repo_window_count(cx), 2);
}

#[gpui::test]
fn a_removed_workspace_leaves_the_reopen_history(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let workspace = add_workspace(&fixture, "first");
    let (window, mut cx) = open_tabs(std::slice::from_ref(&fixture), cx);
    let cx = &mut cx;
    cx.cx.update(|cx| open_repo_window(workspace, cx));
    settle_visual(cx);
    click(cx, "repo-tab-0");

    click(cx, "workspace-switcher-button");
    let row = cx
        .debug_bounds("repo-switcher-workspace-first")
        .expect("workspace row");
    cx.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::default());
    settle_visual(cx);
    click(cx, "context-menu-Forget");
    settle(&mut cx.cx);
    assert_eq!(open_paths(window, cx), [root(&fixture)]);

    keys(cx, &format!("{MOD}-shift-t"));
    settle(&mut cx.cx);
    assert_eq!(open_paths(window, cx), [root(&fixture)]);
}

#[gpui::test]
fn a_picked_workspace_opens_its_tab_and_alt_switches_in_place(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let first = normalize_repository_path(&add_workspace(&fixture, "first"));
    let second = normalize_repository_path(&add_workspace(&fixture, "second"));
    let (window, mut cx) = open_tabs(std::slice::from_ref(&fixture), cx);
    let cx = &mut cx;
    let mut pick = |name: &str, modifiers: Modifiers| {
        click(cx, "workspace-switcher-button");
        let row = selector(format!("repo-switcher-workspace-{name}"));
        let row = cx.debug_bounds(row).expect("workspace row");
        cx.simulate_click(row.center(), modifiers);
        settle(&mut cx.cx);
        settle_visual(cx);
        open_paths(window, cx)
    };

    assert_eq!(pick("first", Modifiers::default()), [root(&fixture), first]);
    assert_eq!(pick("second", Modifiers::alt()), [root(&fixture), second]);
}

#[gpui::test]
fn enter_opens_the_picked_workspace_in_a_tab_and_alt_enter_switches_in_place(
    cx: &mut TestAppContext,
) {
    let fixture = LinearFixture::build();
    let first = normalize_repository_path(&add_workspace(&fixture, "first"));
    let second = normalize_repository_path(&add_workspace(&fixture, "second"));
    let (window, mut cx) = open_tabs(std::slice::from_ref(&fixture), cx);
    let cx = &mut cx;
    let mut pick = |query: &str, enter: &str| {
        click(cx, "workspace-switcher-button");
        cx.simulate_input(query);
        keys(cx, enter);
        settle(&mut cx.cx);
        settle_visual(cx);
        open_paths(window, cx)
    };

    assert_eq!(pick("first", "enter"), [root(&fixture), first]);
    assert_eq!(pick("second", "alt-enter"), [root(&fixture), second]);
}

#[gpui::test]
fn the_palette_offers_a_workspace_tab_only_while_tabs_are_on(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let first = normalize_repository_path(&add_workspace(&fixture, "first"));
    let (window, mut cx) = open_tabs(std::slice::from_ref(&fixture), cx);
    let tab = window
        .read_with(&cx.cx, |tabs, _| tabs.tabs()[0].clone())
        .expect("tabbed repository window");
    cx.update(|_, cx| CommandPalette::open("".into(), Some(tab), cx));
    let palette = opened_window(&mut cx.cx);
    let mut palette_cx = VisualTestContext::from_window(palette, &cx.cx);
    palette_cx.simulate_input("first");
    let row = "command-palette-open-workspace-first";
    let mut row_with_tabs = |on: bool| {
        palette_cx.update(|_, cx| config::update(cx, |config| config.layout.repo_tabs = on));
        settle_visual(&mut palette_cx);
        palette_cx.debug_bounds(row)
    };

    assert_eq!(row_with_tabs(false), None);
    let row = row_with_tabs(true).expect("open in new tab row");
    palette_cx.simulate_click(row.center(), Modifiers::default());
    settle(&mut cx.cx);

    assert_eq!(open_paths(window, &cx), [root(&fixture), first]);
    assert_eq!(repo_window_count(&cx), 1);
}

#[gpui::test]
fn closing_a_background_tab_keeps_typing_in_the_active_one(cx: &mut TestAppContext) {
    let (window, mut cx) = open_tabs(&fixtures::<2>(), cx);
    let cx = &mut cx;
    let summary = active_tab(window, cx).read_with(cx, |view, _| view.summary_input());
    cx.focus(&summary);

    let background = cx.debug_bounds("repo-tab-0").expect("first tab");
    cx.simulate_mouse_down(
        background.center(),
        MouseButton::Middle,
        Modifiers::default(),
    );
    settle_visual(cx);
    assert_eq!(open_paths(window, cx).len(), 1);
    cx.simulate_input("draft");

    assert_eq!(summary.read_with(cx, |input, _| input.text()), "draft");
}

#[gpui::test]
fn a_prompt_gets_typing_again_when_its_tab_comes_back(cx: &mut TestAppContext) {
    let (window, mut cx) = open_tabs(&fixtures::<2>(), cx);
    let cx = &mut cx;
    tab_menu(cx, "repo-tab-1", jayjay_i18n::repo::edit_alias_action());
    let prompt = active_tab(window, cx)
        .read_with(cx, |view, _| view.text_modal_input())
        .expect("alias prompt");

    keys(cx, "ctrl-tab");
    keys(cx, "ctrl-tab");
    cx.simulate_input("alias");

    assert!(prompt.read_with(cx, |input, _| input.text().contains("alias")));
}

#[gpui::test]
fn tab_menus_open_over_a_repository_that_failed_to_open(cx: &mut TestAppContext) {
    let repos = fixtures::<1>();
    let (window, mut cx) = open_tabs(&repos, cx);
    let cx = &mut cx;
    let missing = repos[0].path.parent().unwrap().join("missing");
    cx.cx.update(|cx| open_repo_window(missing, cx));
    settle_visual(cx);
    assert_eq!(open_paths(window, cx).len(), 2);

    click(cx, "repo-tab-open");

    assert!(menu_shows(cx, &jayjay_i18n::repo::repository_list()));
}

#[gpui::test]
fn dragging_a_tab_reorders_it(cx: &mut TestAppContext) {
    let repos @ [first, second, third] = &fixtures();
    let (window, mut cx) = open_tabs(repos, cx);
    let cx = &mut cx;
    let source = cx.debug_bounds("repo-tab-0").expect("first tab");
    let target = cx.debug_bounds("repo-tab-2").expect("third tab");

    cx.simulate_mouse_down(source.center(), MouseButton::Left, Modifiers::default());
    settle_visual(cx);
    let short_of_middle = point(target.center().x - px(4.), target.center().y);
    cx.simulate_mouse_move(short_of_middle, MouseButton::Left, Modifiers::default());
    settle_visual(cx);
    assert_eq!(
        open_paths(window, cx),
        [root(first), root(second), root(third)],
        "a tab moves only once the pointer passes the middle of the one it crosses"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    settle_visual(cx);
    assert!(
        cx.debug_bounds("help-tag").is_none(),
        "the tab under a dragged one keeps its path to itself"
    );

    let past_middle = point(target.center().x + px(4.), target.center().y);
    cx.simulate_mouse_move(past_middle, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(past_middle, MouseButton::Left, Modifiers::default());
    settle_visual(cx);
    assert_eq!(
        open_paths(window, cx),
        [root(second), root(third), root(first)]
    );
    assert_eq!(active_path(window, cx), root(first));

    let other = cx.debug_bounds("repo-tab-0").expect("first tab").center();
    cx.simulate_mouse_move(other, None, Modifiers::default());
    settle_visual(cx);
    assert_eq!(
        open_paths(window, cx),
        [root(second), root(third), root(first)],
        "the drag ended with the release"
    );
}

#[gpui::test]
fn closing_the_last_tab_closes_the_window(cx: &mut TestAppContext) {
    let (_, mut cx) = open_tabs(&fixtures::<1>(), cx);
    let cx = &mut cx;

    let close = cx.debug_bounds("repo-tab-close-0").expect("close button");
    cx.simulate_mouse_down(close.center(), MouseButton::Left, Modifiers::default());
    settle(&mut cx.cx);

    let windows = cx.cx.windows();
    assert_eq!(windows.len(), 1);
    assert!(windows[0].downcast::<RepoListWindow>().is_some());
}

#[gpui::test]
fn tab_menu_closes_the_others_and_moves_a_tab_to_its_own_window(cx: &mut TestAppContext) {
    let repos @ [first, _, third] = &fixtures();
    let (window, mut cx) = open_tabs(repos, cx);
    let cx = &mut cx;
    let moved = window
        .read_with(&cx.cx, |tabs, _| tabs.tabs()[1].clone())
        .expect("tabbed repository window");

    tab_menu(
        cx,
        "repo-tab-1",
        jayjay_i18n::menu::move_tab_to_new_window(),
    );
    settle(&mut cx.cx);
    assert_eq!(repo_window_count(cx), 2);
    assert_eq!(open_paths(window, cx), [root(first), root(third)]);
    let new_window = cx
        .cx
        .windows()
        .into_iter()
        .filter_map(|handle| handle.downcast::<RepoTabs>())
        .find(|handle| *handle != window)
        .expect("the tab's own window");
    assert_eq!(
        active_tab(new_window, cx),
        moved,
        "the view moves, with its draft and selection"
    );

    tab_menu(cx, "repo-tab-0", jayjay_i18n::menu::close_other_tabs());
    assert_eq!(open_paths(window, cx), [root(first)]);
    assert_eq!(repo_window_count(cx), 2);
}

#[gpui::test]
fn tab_menu_edits_the_alias_of_its_own_repository(cx: &mut TestAppContext) {
    let repos @ [first, _] = &fixtures();
    let (window, mut cx) = open_tabs(repos, cx);
    let cx = &mut cx;

    tab_menu(cx, "repo-tab-0", jayjay_i18n::repo::edit_alias_action());
    assert_eq!(active_path(window, cx), root(first));
    let editing = window.read_with(&cx.cx, |tabs, cx| {
        tabs.active_tab().read(cx).has_text_modal()
    });
    assert!(editing.expect("tabbed repository window"));
}

#[gpui::test]
fn switching_tabs_does_not_replay_the_sidebar_slide(cx: &mut TestAppContext) {
    let repos = fixtures::<2>();
    let (window, mut cx) = open_tabs(&repos, cx);
    let cx = &mut cx;

    for hidden in [true, false] {
        let active = window
            .read_with(&cx.cx, |tabs, _| tabs.active_tab().clone())
            .expect("tabbed repository window");
        active.update(cx, |view, cx| view.toggle_sidebar(cx));
        settle_slide(cx);
        let layout = |cx: &mut VisualTestContext| {
            ["detail-pane", "workspace-switcher-button"]
                .map(|part| cx.debug_bounds(part).expect(part))
        };
        let settled = layout(cx);

        cx.update(|_, cx| cx.set_reduce_motion(false));
        keys(cx, "ctrl-tab");
        assert_eq!(layout(cx), settled, "sidebar hidden: {hidden}");
        cx.update(|_, cx| cx.set_reduce_motion(true));
    }
}

#[gpui::test]
fn new_tab_menu_reopens_a_recent_repository(cx: &mut TestAppContext) {
    let repos @ [first, second] = &fixtures();
    let (window, mut cx) = open_tabs(repos, cx);
    let cx = &mut cx;
    keys(cx, &format!("{MOD}-w"));
    assert_eq!(open_paths(window, cx), [root(first)]);

    click(cx, "repo-tab-open");
    assert!(menu_shows(
        cx,
        &jayjay_i18n::menu::open_repository_ellipsis()
    ));
    assert!(menu_shows(cx, &jayjay_i18n::repo::repository_list()));
    let name = root(second)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    click(cx, selector(format!("context-menu-{name}")));
    settle(&mut cx.cx);

    assert_eq!(open_paths(window, cx), [root(first), root(second)]);
    assert_eq!(active_path(window, cx), root(second));
}

#[gpui::test]
fn tabs_that_do_not_fit_are_listed_under_more(cx: &mut TestAppContext) {
    let repos = fixtures::<6>();
    let (window, mut cx) = open_tabs(&repos, cx);
    let cx = &mut cx;
    assert!(cx.debug_bounds("repo-tab-more").is_none());

    cx.simulate_resize(size(px(420.), px(700.)));
    settle_visual(cx);

    assert!(
        cx.debug_bounds("repo-tab-5").is_some(),
        "the active tab stays in the row"
    );
    assert!(cx.debug_bounds("repo-tab-0").is_none());
    click(cx, "repo-tab-more");
    let hidden = root(&repos[0]);
    let folder = |path: &std::path::Path| path.file_name().unwrap().to_string_lossy().into_owned();
    let label = format!("{} {}", folder(&hidden), folder(hidden.parent().unwrap()));
    click(cx, selector(format!("context-menu-{label}")));
    assert_eq!(active_path(window, cx), hidden);
    assert!(cx.debug_bounds("repo-tab-0").is_some());
}

#[gpui::test]
fn turning_tabs_off_brings_back_one_window_per_repository(cx: &mut TestAppContext) {
    let repos @ [first, second] = &fixtures();
    let (window, mut cx) = open_tabs(&repos[..1], cx);
    let cx = &mut cx;
    assert!(cx.debug_bounds("repo-tab-strip").is_some());

    cx.cx
        .update(|cx| config::update(cx, |config| config.layout.repo_tabs = false));
    settle_visual(cx);
    assert!(cx.debug_bounds("repo-tab-strip").is_none());

    cx.cx.update(|cx| open_repo_window(second.path.clone(), cx));
    settle(&mut cx.cx);
    assert_eq!(repo_window_count(cx), 2);
    assert_eq!(open_paths(window, cx), [root(first)]);
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn application_menus_cascade_from_the_menu_button(cx: &mut TestAppContext) {
    let (_, mut cx) = open_tabs(&fixtures::<1>(), cx);
    let cx = &mut cx;
    cx.cx.update(jayjay_gpui::app::menus::install);
    settle_visual(cx);
    assert!(
        cx.debug_bounds(selector(format!(
            "app-menu-bar-{}",
            jayjay_i18n::menu::view()
        )))
        .is_none(),
        "the tab strip replaces the menu bar"
    );

    click(cx, "app-menu-button");
    assert!(cx.debug_bounds("app-menu-root").is_some());
    click(
        cx,
        selector(format!("app-menu-root-{}", jayjay_i18n::menu::view())),
    );
    let item = selector(format!(
        "app-menu-item-{}",
        jayjay_i18n::menu::show_operation_log()
    ));
    assert!(cx.debug_bounds(item).is_some());

    keys(cx, "left down right enter");
    assert!(
        cx.debug_bounds("app-menu-root").is_none(),
        "Enter ran an item"
    );
}

#[gpui::test]
fn a_description_panel_leaves_the_diff_in_sight_under_a_tab_strip(cx: &mut TestAppContext) {
    let repos = &fixtures::<2>();
    let long = format!("Long\n{}End", "description line\n".repeat(100));
    run_jj_in(&repos[1].path, &["describe", "-r", "@", "-m", &long]);
    let (_, mut cx) = open_tabs(repos, cx);
    let cx = &mut cx;
    cx.simulate_resize(size(px(1000.), px(420.)));
    settle_visual(cx);
    click(cx, "description-expansion");

    assert!(cx.debug_bounds("repo-tab-strip").is_some());
    let panel = cx.debug_bounds("description-panel").expect("panel");
    assert!(panel.bottom() <= px(420. - 24.), "{panel:?}");
}
