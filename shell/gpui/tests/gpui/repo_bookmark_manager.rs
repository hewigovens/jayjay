use crate::harness::*;
use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualContext, VisualTestContext};
use jayjay_core::{RemoteSyncStatus, Repo};
use jayjay_gpui::app::actions::OpenBookmarkManager;
use jayjay_gpui::app::config::{self, AppConfigStore};
use jayjay_gpui::repo::RepoWindow;
use jayjay_gpui::windows::bookmark_manager::BookmarkManagerView;
use jj_test::{LinearFixture, run_git, run_jj_in};

fn open_manager(view: &Entity<RepoWindow>, repo_cx: &mut VisualTestContext) -> VisualTestContext {
    repo_cx.focus(view);
    repo_cx.dispatch_action(OpenBookmarkManager);
    settle_visual(repo_cx);
    let manager_window = repo_cx
        .cx
        .windows()
        .into_iter()
        .find(|window| window.downcast::<BookmarkManagerView>().is_some())
        .expect("bookmark manager window");
    let mut manager_cx = VisualTestContext::from_window(manager_window, &repo_cx.cx);
    settle_visual(&mut manager_cx);
    manager_cx
}

#[gpui::test]
fn bookmark_manager_follows_a_forge_capability_change(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let _remote = create_tracked_bookmark(&fixture, "tracked");
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager_cx = open_manager(&view, repo_cx);

    run_git(
        &fixture.path,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/example/repo.git",
        ],
    );
    view.update_in(&mut manager_cx, |view, _, cx| {
        view.view_model().update(cx, |vm, cx| vm.refresh(false, cx));
    });
    settle_visual(&mut manager_cx);
    let row = manager_cx
        .debug_bounds("bookmark-row-tracked")
        .expect("tracked bookmark row");
    manager_cx.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::default());
    settle_visual(&mut manager_cx);

    assert!(
        manager_cx
            .debug_bounds("bookmark-context-Pull Request on GitHub")
            .is_some()
    );
}

#[gpui::test]
fn bookmark_manager_uses_the_global_font_size(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager_cx = open_manager(&view, repo_cx);
    let before = rendered_height(&mut manager_cx, "bookmark-manager-title");

    zoom_to_max(&mut manager_cx);

    let after = rendered_height(&mut manager_cx, "bookmark-manager-title");
    assert!(
        after > before,
        "global zoom should increase the Bookmark Manager title from {before:?}, got {after:?}"
    );
}

fn open_rename(manager_cx: &mut VisualTestContext) {
    let row = manager_cx
        .debug_bounds("bookmark-row-rename-me")
        .expect("bookmark to rename");
    manager_cx.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::default());
    settle_visual(manager_cx);
    let rename = manager_cx
        .debug_bounds("bookmark-context-Rename")
        .expect("rename menu item");
    manager_cx.simulate_click(rename.center(), Modifiers::default());
    settle_visual(manager_cx);
}

fn replace_rename_name(manager_cx: &mut VisualTestContext, name: &str) {
    let input = manager_cx
        .debug_bounds("bookmark-rename-input")
        .expect("rename input");
    manager_cx.simulate_click(input.center(), Modifiers::default());
    manager_cx.simulate_keystrokes(&format!("{}-a", jayjay_gpui::platform::MOD_KEY));
    manager_cx.simulate_input(name);
    settle_visual(manager_cx);
}

fn live_bookmark_names(path: &std::path::Path) -> Vec<String> {
    Repo::open(path)
        .expect("open fixture")
        .list_bookmarks()
        .expect("list bookmarks")
        .into_iter()
        .filter(|bookmark| !bookmark.is_deleted)
        .map(|bookmark| bookmark.name)
        .collect()
}

#[gpui::test]
fn bookmark_count_and_manager_ignore_deleted_until_requested(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let _remote = create_tracked_bookmark(&fixture, "stale");
    run_jj_in(&fixture.path, &["bookmark", "delete", "stale"]);
    let (view, repo_cx) = open_fixture(&fixture, cx);

    assert!(repo_cx.debug_bounds("bookmarks-button-1").is_some());
    let mut manager_cx = open_manager(&view, repo_cx);

    assert!(manager_cx.debug_bounds("bookmark-stat-active-1").is_some());
    assert!(manager_cx.debug_bounds("bookmark-stat-deleted-1").is_some());
    assert!(manager_cx.debug_bounds("bookmark-row-main").is_some());
    assert!(manager_cx.debug_bounds("bookmark-row-stale").is_none());

    let show_deleted = manager_cx
        .debug_bounds("bookmark-show-deleted")
        .expect("show deleted checkbox");
    assert!(
        show_deleted.top()
            >= manager_cx
                .debug_bounds("bookmark-row-main")
                .unwrap()
                .bottom()
    );
    manager_cx.simulate_click(show_deleted.center(), Modifiers::default());
    settle_visual(&mut manager_cx);

    assert!(manager_cx.debug_bounds("bookmark-row-stale").is_some());
    assert!(manager_cx.debug_bounds("bookmark-filter").is_none());
    let search = manager_cx.debug_bounds("bookmark-search").unwrap();
    manager_cx.simulate_click(search.center(), Modifiers::default());
    settle_visual(&mut manager_cx);
    assert!(manager_cx.debug_bounds("bookmark-filter").is_some());
    manager_cx.simulate_input("stale");
    settle_visual(&mut manager_cx);
    assert!(manager_cx.debug_bounds("bookmark-row-main").is_none());
    assert!(manager_cx.debug_bounds("bookmark-row-stale").is_some());
}

#[gpui::test]
fn bookmark_manager_push_goes_through_the_repo_window(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let _remote = create_tracked_bookmark(&fixture, "tracked");
    run_jj_in(&fixture.path, &["describe", "-m", "wip"]);
    run_jj_in(&fixture.path, &["bookmark", "set", "tracked", "-r", "@"]);
    let remote_status = |fixture: &LinearFixture| {
        Repo::open(&fixture.path)
            .expect("open fixture")
            .list_bookmarks()
            .expect("list bookmarks")
            .into_iter()
            .find(|bookmark| bookmark.name == "tracked")
            .and_then(|bookmark| bookmark.remote_targets.first().map(|target| target.status))
    };
    assert_eq!(remote_status(&fixture), Some(RemoteSyncStatus::Ahead));
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager_cx = open_manager(&view, repo_cx);

    let row = manager_cx
        .debug_bounds("bookmark-row-tracked")
        .expect("tracked bookmark row");
    manager_cx.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::default());
    settle_visual(&mut manager_cx);
    let push = manager_cx
        .debug_bounds("bookmark-context-Push")
        .expect("push menu item");
    manager_cx.simulate_click(push.center(), Modifiers::default());
    settle_visual(&mut manager_cx);

    assert_eq!(remote_status(&fixture), Some(RemoteSyncStatus::Synced));
    view.read_with(&manager_cx, |view, cx| {
        assert!(view.view_model().read(cx).error.is_none());
        assert!(
            view.toast().is_some(),
            "the repo window's push pipeline reports the result"
        );
    });
}

#[gpui::test]
fn bookmark_manager_rename_rewrites_the_local_name(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(
        &fixture.path,
        &["bookmark", "create", "rename-me", "-r", "@"],
    );
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager_cx = open_manager(&view, repo_cx);
    open_rename(&mut manager_cx);

    assert!(
        manager_cx.debug_bounds("bookmark-rename-primary").is_some(),
        "rename modal should open"
    );
    replace_rename_name(&mut manager_cx, "renamed");
    let primary = manager_cx
        .debug_bounds("bookmark-rename-primary")
        .expect("rename submit");
    manager_cx.simulate_click(primary.center(), Modifiers::default());
    settle_visual(&mut manager_cx);

    assert!(manager_cx.debug_bounds("bookmark-row-renamed").is_some());
    assert!(manager_cx.debug_bounds("bookmark-row-rename-me").is_none());
    assert!(manager_cx.debug_bounds("bookmark-rename-primary").is_none());

    let names = live_bookmark_names(&fixture.path);
    assert!(names.iter().any(|name| name == "renamed"));
    assert!(!names.iter().any(|name| name == "rename-me"));
}

#[gpui::test]
fn bookmark_manager_rename_keeps_the_prompt_when_the_name_is_taken(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(
        &fixture.path,
        &["bookmark", "create", "rename-me", "-r", "@"],
    );
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager_cx = open_manager(&view, repo_cx);
    open_rename(&mut manager_cx);

    replace_rename_name(&mut manager_cx, "main");
    let primary = manager_cx
        .debug_bounds("bookmark-rename-primary")
        .expect("rename submit");
    manager_cx.simulate_click(primary.center(), Modifiers::default());
    settle_visual(&mut manager_cx);

    assert!(
        manager_cx.debug_bounds("bookmark-rename-primary").is_some(),
        "occupied rename must keep the prompt open"
    );
    assert!(manager_cx.debug_bounds("bookmark-rename-error").is_some());
    assert!(manager_cx.debug_bounds("bookmark-row-rename-me").is_some());
    assert!(manager_cx.debug_bounds("bookmark-row-main").is_some());

    let names = live_bookmark_names(&fixture.path);
    assert!(names.iter().any(|name| name == "rename-me"));
    assert!(names.iter().any(|name| name == "main"));
}

#[gpui::test]
fn bookmark_manager_rename_ignores_an_unchanged_name(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(
        &fixture.path,
        &["bookmark", "create", "rename-me", "-r", "@"],
    );
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager_cx = open_manager(&view, repo_cx);
    open_rename(&mut manager_cx);

    let primary = manager_cx
        .debug_bounds("bookmark-rename-primary")
        .expect("rename submit");
    manager_cx.simulate_click(primary.center(), Modifiers::default());
    settle_visual(&mut manager_cx);

    assert!(
        manager_cx.debug_bounds("bookmark-rename-primary").is_some(),
        "unchanged name must not submit"
    );
    assert!(manager_cx.debug_bounds("bookmark-rename-error").is_none());
    assert!(manager_cx.debug_bounds("bookmark-row-rename-me").is_some());
}

fn click_manager(cx: &mut VisualTestContext, id: &'static str) {
    let bounds = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle_visual(cx);
}

#[gpui::test]
fn bookmark_search_reveals_remote_matches_then_restores_disclosure(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let _remote = fixture.add_bare_origin();
    run_git(
        &fixture.path,
        &["update-ref", "refs/remotes/origin/team/remote", "HEAD"],
    );
    run_jj_in(&fixture.path, &["git", "import"]);
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager = open_manager(&view, repo_cx);
    let remote = "bookmark-row-team/remote";
    assert!(manager.debug_bounds(remote).is_some());
    click_manager(&mut manager, "bookmark-remote");
    assert!(manager.debug_bounds(remote).is_none());
    let initial = manager.debug_bounds("bookmark-row-main").unwrap();
    click_manager(&mut manager, "bookmark-search");
    assert_eq!(
        initial.top(),
        manager.debug_bounds("bookmark-row-main").unwrap().top()
    );
    manager.simulate_input("remote");
    settle_visual(&mut manager);
    assert!(manager.debug_bounds(remote).is_some());
    keys(&mut manager, "escape");
    assert!(manager.debug_bounds("bookmark-filter").is_none());
    assert!(manager.debug_bounds(remote).is_none());
    assert!(manager.debug_bounds("bookmark-row-main").is_some());
    click_manager(&mut manager, "bookmark-remote");
    assert!(manager.debug_bounds(remote).is_some());
}

#[gpui::test]
fn bookmark_view_mode_survives_config_reload_independently_of_files(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(
        &fixture.path,
        &["bookmark", "create", "topic/one", "-r", "@"],
    );
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager = open_manager(&view, repo_cx);
    for tree in [true, false] {
        click_manager(&mut manager, "bookmark-tree");
        keys(&mut manager, "escape");
        repo_cx.update(|_, cx| {
            let saved = toml::to_string_pretty(config::current(cx).as_ref()).unwrap();
            let restored = toml::from_str(&saved).unwrap();
            cx.set_global(AppConfigStore::new_ephemeral(restored));
            assert!(!config::current(cx).diff.tree_file_list);
        });
        manager = open_manager(&view, repo_cx);
        assert_eq!(
            manager.debug_bounds("bookmark-group-Local-topic").is_some(),
            tree
        );
        assert_eq!(
            manager.debug_bounds("bookmark-row-topic/one").is_some(),
            !tree
        );
    }
}

#[gpui::test]
fn bookmark_tree_search_and_rename_keep_the_full_target(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(
        &fixture.path,
        &[
            "bookmark",
            "create",
            "feature/auth/login",
            "fix/login",
            "-r",
            "@",
        ],
    );
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager = open_manager(&view, repo_cx);
    let leaf = "bookmark-row-feature/auth/login";
    assert!(manager.debug_bounds(leaf).is_some());
    click_manager(&mut manager, "bookmark-tree");
    assert!(manager.debug_bounds(leaf).is_none());
    click_manager(&mut manager, "bookmark-group-Local-feature");
    let parent = manager
        .debug_bounds("bookmark-group-Local-feature")
        .unwrap();
    let child = manager
        .debug_bounds("bookmark-group-Local-feature/auth")
        .unwrap();
    assert_eq!(parent.bottom(), child.top());
    click_manager(&mut manager, "bookmark-group-Local-feature/auth");
    assert!(manager.debug_bounds(leaf).is_some());
    click_manager(&mut manager, "bookmark-group-Local-feature");
    click_manager(&mut manager, "bookmark-search");
    manager.simulate_input("login");
    settle_visual(&mut manager);
    click_manager(&mut manager, "bookmark-group-Local-feature");
    assert!(manager.debug_bounds(leaf).is_none());
    click_manager(&mut manager, "bookmark-filter");
    manager.simulate_keystrokes(&format!("{}-a", jayjay_gpui::platform::MOD_KEY));
    manager.simulate_input("auth/login");
    settle_visual(&mut manager);
    let row = manager
        .debug_bounds(leaf)
        .expect("search reveals nested match");
    manager.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::default());
    settle_visual(&mut manager);
    click_manager(&mut manager, "bookmark-context-Rename");
    replace_rename_name(&mut manager, "signed-in");
    click_manager(&mut manager, "bookmark-rename-primary");
    let names = live_bookmark_names(&fixture.path);
    assert!(names.iter().any(|n| n == "signed-in"));
    assert!(names.iter().any(|n| n == "fix/login"));
    assert!(!names.iter().any(|n| n == "feature/auth/login"));
}

#[gpui::test]
fn bookmark_rows_align_with_a_short_first_bookmark_in_both_modes(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(
        &fixture.path,
        &["bookmark", "create", "a", "z/one", "-r", "@"],
    );
    let (view, repo_cx) = open_fixture(&fixture, cx);
    let mut manager = open_manager(&view, repo_cx);
    let main = manager.debug_bounds("bookmark-row-main").unwrap();
    assert_eq!(
        main.bottom(),
        manager.debug_bounds("bookmark-row-z/one").unwrap().top()
    );
    keys(&mut manager, "tab");
    press(&mut manager, "enter");
    let group = manager.debug_bounds("bookmark-group-Local-z").unwrap();
    assert_eq!(
        manager.debug_bounds("bookmark-row-main").unwrap().bottom(),
        group.top()
    );
    assert!(group.size.height < main.size.height);
    click_manager(&mut manager, "bookmark-group-Local-z");
    let child = manager.debug_bounds("bookmark-row-z/one").unwrap();
    assert_eq!(group.bottom(), child.top());
    assert_eq!(child.size.height, main.size.height);
}
