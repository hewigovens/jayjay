use crate::harness::{install_test_globals, settle_visual};
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use jayjay_core::repositories::normalize_repository_path;
use jayjay_gpui::app::{config, repositories};
use jayjay_gpui::repo::{RepoWindow, open_repo_window};
use jayjay_gpui::windows::repo_list::RepoListWindow;
use jj_test::{LinearFixture, run_jj_in};

fn normalized_path(directory: &tempfile::TempDir) -> String {
    normalize_repository_path(directory.path())
        .to_string_lossy()
        .into_owned()
}

#[gpui::test]
fn pinning_a_recent_repo_moves_it_without_opening_it(cx: &mut TestAppContext) {
    let repository = tempfile::tempdir().expect("recent repository directory");
    let repository_path = normalized_path(&repository);
    install_test_globals(cx);
    cx.update(|cx| {
        config::update(cx, |cfg| {
            cfg.recent_repos = vec![repository_path.clone()];
        });
        RepoListWindow::open(cx);
    });
    cx.run_until_parked();
    let window = cx.windows().last().copied().expect("repo list window");
    let mut visual = VisualTestContext::from_window(window, cx);
    settle_visual(&mut visual);

    let pin = visual
        .debug_bounds("repo-list-pin-0")
        .expect("pin recent repository button");
    visual.simulate_click(pin.center(), Modifiers::default());
    settle_visual(&mut visual);

    assert_eq!(
        visual.cx.update(repositories::current),
        vec![repository_path]
    );
    assert!(visual.debug_bounds("repo-list-pinned-row-0").is_some());
    assert_eq!(
        visual
            .cx
            .windows()
            .iter()
            .filter(|handle| handle.downcast::<RepoWindow>().is_some())
            .count(),
        0,
        "pinning must not open a repository window"
    );

    let unpin = visual
        .debug_bounds("repo-list-pinned-pin-0")
        .expect("unpin repository button");
    visual.simulate_click(unpin.center(), Modifiers::default());
    settle_visual(&mut visual);
    assert!(visual.cx.update(repositories::current).is_empty());
    assert!(visual.debug_bounds("repo-list-row-0").is_some());
}

#[gpui::test]
fn unpinning_returns_a_repository_to_recent_behind_the_startup_entry(cx: &mut TestAppContext) {
    let repository = tempfile::tempdir().expect("pinned repository directory");
    let repository_path = normalized_path(&repository);
    let startup = tempfile::tempdir().expect("last opened repository directory");
    let startup_path = normalized_path(&startup);
    install_test_globals(cx);
    cx.update(|cx| {
        config::update(cx, |cfg| cfg.recent_repos = vec![startup_path.clone()]);
        repositories::set_pinned(cx, repository.path(), true);
        RepoListWindow::open(cx);
    });
    cx.run_until_parked();
    let window = cx.windows().last().copied().expect("repo list window");
    let mut visual = VisualTestContext::from_window(window, cx);
    settle_visual(&mut visual);

    let unpin = visual
        .debug_bounds("repo-list-pinned-pin-0")
        .expect("unpin repository button");
    visual.simulate_click(unpin.center(), Modifiers::default());
    settle_visual(&mut visual);

    assert!(visual.cx.update(repositories::current).is_empty());
    assert_eq!(
        visual
            .cx
            .update(|cx| config::current(cx).recent_repos.clone()),
        vec![startup_path, repository_path]
    );
    assert!(visual.debug_bounds("repo-list-row-1").is_some());
}

#[gpui::test]
fn clearing_recent_repositories_preserves_pins(cx: &mut TestAppContext) {
    let pinned_repository = tempfile::tempdir().expect("pinned repository directory");
    let pinned_path = normalized_path(&pinned_repository);
    let recent_repository = tempfile::tempdir().expect("recent repository directory");
    let recent_path = recent_repository.path().to_string_lossy().into_owned();
    install_test_globals(cx);
    cx.update(|cx| {
        config::update(cx, |cfg| {
            cfg.recent_repos = vec![pinned_path.clone(), recent_path];
        });
        repositories::set_pinned(cx, pinned_repository.path(), true);
        RepoListWindow::open(cx);
    });
    cx.run_until_parked();
    let window = cx.windows().last().copied().expect("repo list window");
    let mut visual = VisualTestContext::from_window(window, cx);
    settle_visual(&mut visual);

    let clear = visual
        .debug_bounds("repo-list-clear")
        .expect("clear recent repositories button");
    visual.simulate_click(clear.center(), Modifiers::default());
    settle_visual(&mut visual);

    assert!(
        visual
            .cx
            .update(|cx| config::current(cx).recent_repos.is_empty())
    );
    assert_eq!(visual.cx.update(repositories::current), vec![pinned_path]);
    assert!(visual.debug_bounds("repo-list-pinned-row-0").is_some());
}

#[gpui::test]
fn repo_list_groups_recent_workspaces_under_their_pinned_root(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let workspace = fixture
        .path
        .parent()
        .expect("fixture parent")
        .join("repo-list-workspace");
    run_jj_in(
        &fixture.path,
        &[
            "workspace",
            "add",
            "--name",
            "repo-list-workspace",
            workspace.to_str().expect("utf8 workspace path"),
        ],
    );
    let root_path = normalize_repository_path(&fixture.path)
        .to_string_lossy()
        .into_owned();
    let workspace_path = normalize_repository_path(&workspace)
        .to_string_lossy()
        .into_owned();
    install_test_globals(cx);
    cx.update(|cx| {
        config::update(cx, |cfg| {
            cfg.recent_repos = vec![root_path.clone(), workspace_path];
        });
        repositories::set_pinned(cx, &fixture.path, true);
        RepoListWindow::open(cx);
    });
    cx.run_until_parked();
    let window = cx.windows().last().copied().expect("repo list window");
    let mut visual = VisualTestContext::from_window(window, cx);
    settle_visual(&mut visual);

    assert!(visual.debug_bounds("repo-list-pinned-group-0").is_some());
    assert!(
        visual
            .debug_bounds("repo-list-pinned-group-0-default")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("repo-list-pinned-group-0-workspace-0")
            .is_some()
    );
    assert!(
        visual.debug_bounds("repo-list-row-0").is_none(),
        "the nested workspace must not remain in Recent Repositories"
    );

    let remove = visual
        .debug_bounds("repo-list-pinned-group-0-workspace-remove-0")
        .expect("nested workspace remove button");
    visual.simulate_click(remove.center(), Modifiers::default());
    settle_visual(&mut visual);

    assert_eq!(
        visual
            .cx
            .update(|cx| config::current(cx).recent_repos.clone()),
        vec![root_path]
    );
    assert!(visual.debug_bounds("repo-list-pinned-group-0").is_none());
    assert!(visual.debug_bounds("repo-list-pinned-row-0").is_some());
}

#[gpui::test]
fn repo_title_switcher_lists_open_windows_and_closed_pins(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let pinned = tempfile::tempdir().expect("pinned repository directory");
    install_test_globals(cx);
    cx.update(|cx| {
        repositories::set_pinned(cx, pinned.path(), true);
        open_repo_window(fixture.path.clone(), cx);
    });
    cx.run_until_parked();
    let window = cx
        .windows()
        .iter()
        .find(|handle| handle.downcast::<RepoWindow>().is_some())
        .copied()
        .expect("repo window");
    let mut visual = VisualTestContext::from_window(window, cx);
    settle_visual(&mut visual);

    let title = visual
        .debug_bounds("repo-switcher-button")
        .expect("repository title switcher");
    let sync = visual
        .debug_bounds("toolbar-sync-cluster")
        .expect("toolbar sync controls");
    assert!(
        title.size.height >= gpui::px(30.),
        "repository title switcher click target should match toolbar controls"
    );
    assert!(
        sync.origin.x + sync.size.width <= title.origin.x,
        "repository title switcher should follow the leading toolbar controls"
    );
    visual.simulate_click(title.center(), Modifiers::default());
    settle_visual(&mut visual);

    assert!(visual.debug_bounds("repo-switcher-panel").is_some());
    assert!(visual.debug_bounds("repo-switcher-open-0").is_some());
    assert!(visual.debug_bounds("repo-switcher-pinned-0").is_some());
}

#[gpui::test]
fn pinned_workspace_nests_under_its_pinned_root_and_unpins_there(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let workspace = fixture
        .path
        .parent()
        .expect("fixture parent")
        .join("repo-list-pinned-workspace");
    run_jj_in(
        &fixture.path,
        &[
            "workspace",
            "add",
            "--name",
            "repo-list-pinned-workspace",
            workspace.to_str().expect("utf8 workspace path"),
        ],
    );
    let root_path = normalize_repository_path(&fixture.path)
        .to_string_lossy()
        .into_owned();
    install_test_globals(cx);
    cx.update(|cx| {
        repositories::set_pinned(cx, &fixture.path, true);
        repositories::set_pinned(cx, &workspace, true);
        RepoListWindow::open(cx);
    });
    cx.run_until_parked();
    let window = cx.windows().last().copied().expect("repo list window");
    let mut visual = VisualTestContext::from_window(window, cx);
    settle_visual(&mut visual);

    assert!(
        visual
            .debug_bounds("repo-list-pinned-group-0-workspace-0")
            .is_some(),
        "the pinned workspace must nest under its pinned root"
    );
    assert!(visual.debug_bounds("repo-list-pinned-row-1").is_none());
    assert!(
        visual
            .debug_bounds("repo-list-pinned-group-0-workspace-remove-0")
            .is_none(),
        "a pinned workspace has nothing to remove from Recent"
    );

    let unpin = visual
        .debug_bounds("repo-list-pinned-group-0-workspace-pin-0")
        .expect("unpin workspace button");
    visual.simulate_click(unpin.center(), Modifiers::default());
    settle_visual(&mut visual);

    assert_eq!(visual.cx.update(repositories::current), vec![root_path]);
    assert!(
        visual
            .debug_bounds("repo-list-pinned-group-0-workspace-remove-0")
            .is_some(),
        "an unpinned workspace joins Recent under its root instead of vanishing"
    );
}
