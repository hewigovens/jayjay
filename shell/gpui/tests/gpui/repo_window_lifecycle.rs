use crate::harness::{focus_view, install_test_globals, keys, settle, settle_visual};
use gpui::{
    AnyWindowHandle, Focusable, KeyBinding, Modifiers, TestAppContext, VisualTestContext, px, size,
};
use jayjay_gpui::app::actions::{CloseWindow, Dismiss};
use jayjay_gpui::app::config;
use jayjay_gpui::repo::{RepoWindow, open_repo_window};
use jayjay_gpui::windows::repo_list::RepoListWindow;
use jj_test::LinearFixture;

#[gpui::test]
fn cmd_w_replaces_last_repo_window_with_repo_list(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    install_test_globals(cx);
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("cmd-w", CloseWindow, None),
            KeyBinding::new("escape", Dismiss, None),
        ]);
    });
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    settle_visual(cx);
    focus_view(&view, cx);

    view.update_in(cx, |view, _, cx| view.open_find(cx));
    cx.simulate_keystrokes("escape");
    view.read_with(cx, |view, _| {
        assert!(view.find_query_text().is_none(), "escape should close find");
    });

    keys(cx, "tab tab");
    assert!(view.read_with(cx, |view, _| view.focused_control().is_some()));
    view.update(cx, |view, cx| {
        view.view_model().update(cx, |vm, cx| {
            vm.error = Some("Refresh failed".into());
            cx.notify();
        });
    });
    keys(cx, "escape");
    view.read_with(cx, |view, cx| {
        assert!(view.view_model().read(cx).error.is_none());
        assert!(view.focused_control().is_some());
    });
    cx.simulate_keystrokes("cmd-w");

    assert_single_repo_list(&cx.cx);
}

#[gpui::test]
fn cmd_w_dismisses_open_overlay_before_closing_repo_window(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    install_test_globals(cx);
    cx.update(|cx| {
        cx.bind_keys([KeyBinding::new("cmd-w", CloseWindow, None)]);
    });
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    settle_visual(cx);
    view.update_in(cx, |view, window, cx| {
        view.focus_handle(cx).focus(window, cx);
        view.open_find(cx);
    });

    cx.simulate_keystrokes("cmd-w");
    view.read_with(cx, |view, _| {
        assert!(view.find_query_text().is_none(), "cmd-w should close find");
    });
    assert_eq!(
        cx.cx.windows().len(),
        1,
        "cmd-w with an overlay open must dismiss the overlay, not the window"
    );

    cx.simulate_keystrokes("cmd-w");

    assert_single_repo_list(&cx.cx);
}

#[gpui::test]
fn cmd_w_remembers_the_window_bounds(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    install_test_globals(cx);
    cx.update(|cx| cx.bind_keys([KeyBinding::new("cmd-w", CloseWindow, None)]));
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    settle_visual(cx);
    focus_view(&view, cx);

    cx.simulate_keystrokes("cmd-w");

    assert!(cx.cx.read(|cx| config::current(cx).window.is_set()));
}

#[gpui::test]
fn native_close_of_last_repo_window_opens_repo_list(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    install_test_globals(cx);
    let mut visual = VisualTestContext::from_window(open_repo(&fixture, cx), cx);

    assert!(visual.simulate_close(), "native close should be accepted");
    settle_visual(&mut visual);

    assert_eq!(repo_list_count(&visual.cx), 1);
}

#[gpui::test]
fn reopened_repo_window_takes_the_remembered_bounds(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    install_test_globals(cx);
    let resized = size(px(1333.), px(777.));
    let mut visual = VisualTestContext::from_window(open_repo(&fixture, cx), cx);
    visual.update(|window, _| window.resize(resized));
    assert!(visual.simulate_close());
    visual.update(|window, _| window.remove_window());
    settle(cx);

    let mut reopened = VisualTestContext::from_window(open_repo(&fixture, cx), cx);

    assert_eq!(reopened.update(|window, _| window.bounds().size), resized);
}

#[gpui::test]
fn repo_list_opens_only_after_last_repo_window_closes(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    install_test_globals(cx);
    let first = cx.add_window(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let second = cx.add_window(|_, cx| RepoWindow::new(fixture.path.clone(), cx));

    first
        .update(cx, |_, window, cx| {
            RepoListWindow::open_if_last_repo_window(cx);
            window.remove_window();
        })
        .expect("close first repo window");
    settle(cx);
    assert_eq!(repo_list_count(cx), 0);

    second
        .update(cx, |_, window, cx| {
            RepoListWindow::open_if_last_repo_window(cx);
            window.remove_window();
        })
        .expect("close second repo window");
    settle(cx);

    assert_single_repo_list(cx);
}

#[gpui::test]
fn removing_a_recent_repo_does_not_open_it(cx: &mut TestAppContext) {
    install_test_globals(cx);
    cx.update(|cx| {
        config::update(cx, |cfg| {
            cfg.recent_repos = vec!["/tmp/recent-repo".to_owned()];
        });
        RepoListWindow::open(cx);
    });
    cx.run_until_parked();
    let window = cx.windows().last().copied().expect("repo list window");
    let mut visual = VisualTestContext::from_window(window, cx);
    settle_visual(&mut visual);
    let remove = visual
        .debug_bounds("repo-list-remove-0")
        .expect("remove recent repository button");

    visual.simulate_click(remove.center(), Modifiers::default());
    settle_visual(&mut visual);

    assert!(
        visual
            .cx
            .update(|cx| config::current(cx).recent_repos.is_empty())
    );
    assert_eq!(
        repo_window_count(&visual.cx),
        0,
        "removing a recent repository must not trigger the row's open action"
    );
}

#[gpui::test]
fn opening_a_recent_repo_replaces_the_repo_list(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    install_test_globals(cx);
    cx.update(|cx| {
        config::update(cx, |cfg| {
            cfg.recent_repos = vec![fixture.path.to_string_lossy().into_owned()];
        });
        RepoListWindow::open(cx);
    });
    cx.run_until_parked();
    let window = cx.windows().last().copied().expect("repo list window");
    let mut visual = VisualTestContext::from_window(window, cx);
    settle_visual(&mut visual);
    let row = visual
        .debug_bounds("repo-list-row-0")
        .expect("recent repository row");

    visual.simulate_click(row.center(), Modifiers::default());
    settle(&mut visual.cx);

    assert_eq!(repo_list_count(&visual.cx), 0);
    assert_eq!(repo_window_count(&visual.cx), 1);
}

#[gpui::test]
fn opening_a_repo_or_its_subdirectory_activates_one_window(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let subdirectory = fixture.path.join("src/nested");
    std::fs::create_dir_all(&subdirectory).unwrap();
    let plain = tempfile::tempdir().unwrap();
    install_test_globals(cx);

    cx.update(|cx| {
        open_repo_window(fixture.path.clone(), cx);
        open_repo_window(subdirectory, cx);
    });
    settle(cx);
    assert_eq!(repo_window_count(cx), 1);

    cx.update(|cx| open_repo_window(plain.path().to_owned(), cx));
    settle(cx);
    assert_eq!(repo_window_count(cx), 2);
}

fn open_repo(fixture: &LinearFixture, cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.update(|cx| open_repo_window(fixture.path.clone(), cx));
    cx.run_until_parked();
    cx.windows()
        .into_iter()
        .find(|handle| handle.downcast::<RepoWindow>().is_some())
        .expect("repo window")
}

fn repo_window_count(cx: &TestAppContext) -> usize {
    cx.windows()
        .iter()
        .filter(|handle| handle.downcast::<RepoWindow>().is_some())
        .count()
}

fn assert_single_repo_list(cx: &TestAppContext) {
    assert_eq!(cx.windows().len(), 1);
    assert_eq!(repo_list_count(cx), 1);
}

fn repo_list_count(cx: &TestAppContext) -> usize {
    cx.windows()
        .iter()
        .filter(|handle| handle.downcast::<RepoListWindow>().is_some())
        .count()
}
