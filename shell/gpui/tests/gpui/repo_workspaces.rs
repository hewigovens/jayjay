use std::fs;

use crate::harness::*;
use gpui::{
    AppContext, Entity, Modifiers, MouseButton, TestAppContext, VisualContext, VisualTestContext,
};
use jayjay_core::workspace_filter_revset;
use jayjay_gpui::repo::RepoWindow;
use jj_test::{LinearFixture, run_jj_in};

fn open_repo_window_view(fixture: &LinearFixture, cx: &mut TestAppContext) -> Entity<RepoWindow> {
    install_test_globals(cx);
    let view = cx.new(|cx| RepoWindow::new(fixture.path.clone(), cx));
    settle(cx); // repo opens async
    view
}

fn submit_workspace_name(view: &Entity<RepoWindow>, name: &str, cx: &mut TestAppContext) {
    view.update(cx, |view, cx| view.open_create_workspace(cx));
    let input = view
        .read_with(cx, |view, _| view.text_modal_input())
        .expect("modal input present once the overlay opens");
    input.update(cx, |input, cx| input.set_text(name.to_owned(), cx));
    view.update(cx, |view, cx| view.submit_text_modal(cx));
}

#[gpui::test]
fn new_workspace_modal_shows_sibling_destination(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let view = open_repo_window_view(&fixture, cx);

    view.update(cx, |view, cx| view.open_create_workspace(cx));

    view.read_with(cx, |view, _| {
        assert!(view.has_text_modal(), "modal should open");
        let subtitle = view.text_modal_subtitle().expect("destination hint");
        let parent = fixture
            .path
            .parent()
            .expect("fixture parent dir")
            .display()
            .to_string();
        assert!(
            subtitle.contains(&parent),
            "subtitle {subtitle:?} should show the sibling parent {parent:?}"
        );
    });
}

#[gpui::test]
fn new_workspace_long_destination_stays_inside_the_modal(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    view.update_in(cx, |view, _, cx| view.open_create_workspace(cx));
    settle_visual(cx);

    let subtitle = cx
        .debug_bounds("overlay-header-subtitle")
        .expect("destination subtitle");
    let primary = cx
        .debug_bounds("text-modal-primary")
        .expect("Create button");
    assert!(
        subtitle.right() <= primary.right(),
        "subtitle {subtitle:?} overflows the modal past {primary:?}"
    );
}

#[gpui::test]
fn create_workspace_adds_sibling_workspace_and_stamps_mutation(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let view = open_repo_window_view(&fixture, cx);

    submit_workspace_name(&view, "feature-ws", cx);

    view.read_with(cx, |view, cx| {
        assert!(!view.has_text_modal(), "modal closes on submit");
        assert!(
            view.view_model()
                .read(cx)
                .last_internal_mutation_at
                .is_some(),
            "workspace add must stamp the fs-watcher echo-suppression window"
        );
    });
    settle(cx);

    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert!(vm.error.is_none(), "workspace add errored: {:?}", vm.error);
        assert!(
            vm.graph.workspaces.iter().any(|ws| ws.name == "feature-ws"),
            "new workspace should appear in the refreshed list: {:?}",
            vm.graph.workspaces
        );
        assert_eq!(
            view.toast().as_deref(),
            Some("Created workspace feature-ws")
        );
    });
    let dest = fixture
        .path
        .parent()
        .expect("fixture parent dir")
        .join("feature-ws");
    assert!(
        dest.join(".jj").exists(),
        "sibling workspace directory should exist at {dest:?}"
    );
    // SwiftUI parity: the created workspace opens in its own window.
    assert_eq!(cx.update(|cx| cx.windows().len()), 1);
}

#[gpui::test]
fn duplicate_workspace_name_error_surfaces(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let existing = fixture
        .path
        .parent()
        .expect("fixture parent dir")
        .join("dupe");
    run_jj_in(
        &fixture.path,
        &[
            "workspace",
            "add",
            "--name",
            "dupe",
            existing.to_str().expect("utf8 dest"),
        ],
    );
    let view = open_repo_window_view(&fixture, cx);

    submit_workspace_name(&view, "dupe", cx);
    settle(cx);

    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert!(
            vm.error.is_some(),
            "duplicate workspace name must surface an error"
        );
    });
}

#[gpui::test]
fn invalid_workspace_name_keeps_modal_and_skips_mutation(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let view = open_repo_window_view(&fixture, cx);

    submit_workspace_name(&view, "../evil", cx);
    settle(cx);

    view.read_with(cx, |view, cx| {
        assert!(view.has_text_modal(), "invalid name keeps the modal open");
        assert!(
            view.toast()
                .is_some_and(|toast| toast.contains("Invalid workspace name")),
            "toast should explain the rejection"
        );
        let vm = view.view_model().read(cx);
        assert!(
            vm.last_internal_mutation_at.is_none(),
            "no mutation may run for a rejected name"
        );
    });
}

#[gpui::test]
fn create_workspace_without_open_repo_shows_toast(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    install_test_globals(cx);
    let view = cx.new(|cx| RepoWindow::new(dir.path().to_path_buf(), cx));
    settle(cx);

    view.update(cx, |view, cx| view.open_create_workspace(cx));

    view.read_with(cx, |view, _| {
        assert!(!view.has_text_modal(), "no modal without an open repo");
        assert_eq!(view.toast().as_deref(), Some("Repository is not open"));
    });
}

#[gpui::test]
fn workspace_chip_menu_acts_on_that_workspace(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let workspace_path = fixture
        .path
        .parent()
        .expect("fixture parent")
        .join("feature-chip");
    run_jj_in(
        &fixture.path,
        &[
            "workspace",
            "add",
            "--name",
            "feature-chip",
            workspace_path.to_str().expect("workspace path UTF-8"),
        ],
    );
    let (view, repo_cx) = open_repo(fixture.path.clone(), cx);
    repo_cx.focus(&view);

    let chip = repo_cx
        .debug_bounds("dag-workspace-feature-chip")
        .expect("workspace chip");
    repo_cx.simulate_mouse_down(chip.center(), MouseButton::Right, Modifiers::default());
    settle_visual(repo_cx);
    assert!(menu_shows(repo_cx, "Open in New Window"));
    assert!(menu_shows(repo_cx, "Copy Workspace Name"));
    assert!(menu_shows(repo_cx, "Rebase Lane onto trunk"));
    assert!(
        !menu_shows(repo_cx, "New Change on Top"),
        "chip menu must not open the change menu"
    );
    let copy_path = repo_cx
        .debug_bounds("context-menu-Copy Path")
        .expect("copy path item");
    repo_cx.simulate_click(copy_path.center(), Modifiers::default());
    let listed_path = view.read_with(repo_cx, |view, cx| {
        view.view_model()
            .read(cx)
            .graph
            .workspaces
            .iter()
            .find(|workspace| workspace.name == "feature-chip")
            .expect("listed workspace")
            .path
            .clone()
    });
    assert_eq!(
        repo_cx
            .cx
            .read_from_clipboard()
            .and_then(|item| item.text()),
        Some(listed_path)
    );

    let chip = repo_cx
        .debug_bounds("dag-workspace-feature-chip")
        .expect("workspace chip");
    repo_cx.simulate_mouse_down(chip.center(), MouseButton::Right, Modifiers::default());
    settle_visual(repo_cx);
    let filter = repo_cx
        .debug_bounds("context-menu-Filter by This Workspace")
        .expect("filter menu item");
    repo_cx.simulate_click(filter.center(), Modifiers::default());
    settle_visual(repo_cx);
    view.read_with(repo_cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(
            vm.revset(),
            workspace_filter_revset("feature-chip").as_str()
        );
        assert!(vm.error.is_none(), "{:?}", vm.error);
        assert!(
            vm.graph
                .changes
                .iter()
                .any(|change| change.workspaces == ["feature-chip"])
        );
    });

    view.update_in(repo_cx, |view, _, cx| {
        view.view_model().update(cx, |vm, _| {
            let workspace = std::sync::Arc::make_mut(&mut vm.graph.workspaces)
                .iter_mut()
                .find(|workspace| workspace.name == "feature-chip")
                .unwrap();
            workspace.is_path_resolved = false;
        });
    });
    let chip = repo_cx
        .debug_bounds("dag-workspace-feature-chip")
        .expect("workspace chip");
    repo_cx.simulate_mouse_down(chip.center(), MouseButton::Right, Modifiers::default());
    settle_visual(repo_cx);
    assert!(menu_shows(repo_cx, "Copy Workspace Name"));
    assert!(!menu_shows(repo_cx, "Open in New Window"));
    assert!(!menu_shows(repo_cx, "Copy Path"));
}

#[gpui::test]
fn a_stale_workspace_marks_the_working_copy_and_updates_from_the_refresh_button(
    cx: &mut TestAppContext,
) {
    let fixture = LinearFixture::build();
    let second = add_workspace(&fixture, "second");
    run_jj_in(
        &fixture.path,
        &["squash", "--from", "@", "--into", "second@"],
    );
    let (view, cx) = open_repo(second.clone(), cx);

    let stale = |view: &Entity<RepoWindow>, cx: &VisualTestContext| {
        view.read_with(cx, |view, cx| {
            let vm = view.view_model().read(cx);
            assert!(vm.error.is_none(), "refresh errored: {:?}", vm.error);
            assert!(!vm.graph.changes.is_empty(), "the graph still loads");
            vm.working_copy_stale
        })
    };
    assert!(stale(&view, cx));
    assert!(cx.debug_bounds("dag-stale-working-copy").is_some());
    assert!(cx.debug_bounds("toolbar-refresh-stale-badge").is_some());

    let refresh = cx.debug_bounds("toolbar-refresh").expect("refresh button");
    cx.simulate_click(refresh.center(), Modifiers::default());
    settle_visual(cx);

    assert!(!stale(&view, cx));
    assert!(cx.debug_bounds("dag-stale-working-copy").is_none());
    assert!(cx.debug_bounds("toolbar-refresh-stale-badge").is_none());
    assert!(second.join("wip1.txt").exists());
}

#[gpui::test]
fn a_sibling_left_stale_by_this_workspace_shows_a_warning_on_its_chip(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let second = add_workspace(&fixture, "second");
    run_jj_in(
        &fixture.path,
        &["squash", "--from", "@", "--into", "second@"],
    );
    add_workspace(&fixture, "fresh");
    let (_view, cx) = open_repo(fixture.path.clone(), cx);

    assert!(cx.debug_bounds("dag-workspace-second").is_some());
    assert!(cx.debug_bounds("dag-stale-workspace-second").is_some());
    assert!(cx.debug_bounds("dag-workspace-fresh").is_some());
    assert!(cx.debug_bounds("dag-stale-workspace-fresh").is_none());
    assert!(cx.debug_bounds("dag-stale-working-copy").is_none());

    run_jj_in(&second, &["workspace", "update-stale"]);
    let refresh = cx.debug_bounds("toolbar-refresh").expect("refresh button");
    cx.simulate_click(refresh.center(), Modifiers::default());
    settle_visual(cx);

    assert!(cx.debug_bounds("dag-workspace-second").is_some());
    assert!(cx.debug_bounds("dag-stale-workspace-second").is_none());
}

#[gpui::test]
fn update_workspace_offers_both_versions_even_when_the_filter_hides_them(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let second = add_workspace(&fixture, "second");
    fs::write(second.join("local.txt"), "agent edit").unwrap();
    run_jj_in(
        &fixture.path,
        &["squash", "--from", "@", "--into", "second@"],
    );
    let (view, cx) = open_repo(second, cx);
    view.update_in(cx, |view, _, cx| {
        view.view_model()
            .update(cx, |vm, cx| vm.apply_revset("none()", cx));
    });
    settle_visual(cx);
    assert!(cx.debug_bounds("sidebar-show-versions").is_none());
    let refresh = cx.debug_bounds("toolbar-refresh").unwrap();
    cx.simulate_click(refresh.center(), Modifiers::default());
    settle_visual(cx);
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(vm.revset(), "none()");
        assert!(vm.graph.changes.is_empty());
    });
    let show = cx
        .debug_bounds("sidebar-show-versions")
        .expect("inspect recovered versions");
    cx.simulate_click(show.center(), Modifiers::default());
    settle_visual(cx);
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(vm.graph.changes.len(), 2);
        assert!(vm.graph.changes.iter().all(|change| change.is_divergent()));
    });
    assert!(cx.debug_bounds("sidebar-show-versions").is_none());
}
