use crate::harness::*;
use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use jayjay_gpui::app::actions::ToggleOperationLog;
use jayjay_gpui::repo::RepoWindow;
use jayjay_gpui::repo::window::context_menu::ContextAction;
use jayjay_gpui::windows::evolog::EvologView;
use jj_test::{LinearFixture, run_jj_in};

fn open_evolog(fixture: &LinearFixture, cx: &mut TestAppContext) -> VisualTestContext {
    let (view, repo_cx) = open_fixture(fixture, cx);
    show_evolog(&view, repo_cx)
}

fn show_evolog(view: &Entity<RepoWindow>, repo_cx: &mut VisualTestContext) -> VisualTestContext {
    repo_cx.simulate_resize(gpui::size(gpui::px(1700.), gpui::px(900.)));
    settle_visual(repo_cx);
    let rev = view.read_with(repo_cx, |view, cx| {
        view.view_model()
            .read(cx)
            .selected_change()
            .expect("workingcopy")
            .selection_revision()
            .to_owned()
    });
    view.update_in(repo_cx, |view, _, cx| {
        view.dispatch_context_action(ContextAction::OpenEvologFor(rev.into()), cx);
    });
    settle_visual(repo_cx);
    assert_eq!(repo_cx.cx.windows().len(), 1);
    let window = repo_cx
        .cx
        .windows()
        .into_iter()
        .find(|window| window.downcast::<RepoWindow>().is_some())
        .expect("repo window");
    let mut evolog_cx = VisualTestContext::from_window(window, &repo_cx.cx);
    settle_visual(&mut evolog_cx);
    evolog_cx
}

fn evolog_view(cx: &VisualTestContext) -> Entity<EvologView> {
    cx.cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<RepoWindow>())
        .expect("repo window")
        .read_with(&cx.cx, |view, _| view.evolution().unwrap())
        .unwrap()
}

#[gpui::test]
fn evolog_uses_the_global_font_size(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let mut evolog_cx = open_evolog(&fixture, cx);
    let before = rendered_height(&mut evolog_cx, "evolog-header");

    zoom_to_max(&mut evolog_cx);

    let after = rendered_height(&mut evolog_cx, "evolog-header");
    assert!(
        after > before,
        "global zoom should increase the Evolution header from {before:?}, got {after:?}"
    );
}

fn select_version(evolog: &Entity<EvologView>, cx: &mut VisualTestContext, index: usize) {
    evolog.update(&mut cx.cx, |view, cx| {
        view.select_version(index, Modifiers::default(), cx);
    });
    settle_visual(cx);
}

fn snapshot_working_copy(fixture: &LinearFixture, contents: &str) {
    std::fs::write(fixture.path.join("wip1.txt"), contents).expect("write working copy");
    run_jj_in(&fixture.path, &["st"]);
}

fn snapshot_image(fixture: &LinearFixture, source: &str) {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(source);
    std::fs::copy(source, fixture.path.join("preview.png")).expect("copy image");
    run_jj_in(&fixture.path, &["st"]);
}

const COLLAPSED_RUN: &str = "evolog-snapshot-run-1-2";

fn click_hide_toggle(cx: &mut VisualTestContext) {
    let toggle = cx
        .debug_bounds("evolog-hide-snapshots")
        .expect("hide snapshots toggle");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
}

#[gpui::test]
fn evolog_hides_consecutive_snapshots_until_toggled_or_expanded(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-m", "described"]);
    for index in 0..3 {
        snapshot_working_copy(&fixture, &format!("snap {index}\n"));
    }

    let mut evolog_cx = open_evolog(&fixture, cx);
    assert!(
        evolog_cx.debug_bounds(COLLAPSED_RUN).is_some(),
        "collapsed snapshot run"
    );

    click_hide_toggle(&mut evolog_cx);
    assert!(
        evolog_cx.debug_bounds(COLLAPSED_RUN).is_none(),
        "turning hide off should show every snapshot row"
    );

    click_hide_toggle(&mut evolog_cx);
    let expand_bounds = evolog_cx
        .debug_bounds(selector(format!("{COLLAPSED_RUN}-label")))
        .expect("collapsed run label");
    evolog_cx.simulate_click(expand_bounds.center(), Modifiers::default());
    settle_visual(&mut evolog_cx);
    assert!(
        evolog_cx.debug_bounds(COLLAPSED_RUN).is_none(),
        "clicking a collapsed run should expand it"
    );

    click_hide_toggle(&mut evolog_cx);
    click_hide_toggle(&mut evolog_cx);
    assert!(
        evolog_cx.debug_bounds(COLLAPSED_RUN).is_some(),
        "hiding again should collapse the expanded run"
    );
}

#[gpui::test]
fn evolog_modifier_selection_diffs_at_most_two_versions(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-m", "described"]);
    for index in 0..4 {
        snapshot_working_copy(&fixture, &format!("version {index}\n"));
    }

    let working_copy = String::from_utf8(
        run_jj_in(
            &fixture.path,
            &["log", "--no-graph", "-r", "@", "-T", "change_id"],
        )
        .stdout,
    )
    .expect("utf-8 change id");
    let mut evolog_cx = open_evolog(&fixture, cx);
    click_hide_toggle(&mut evolog_cx);
    let evolog = evolog_view(&evolog_cx);

    evolog.update(&mut evolog_cx.cx, |view, cx| {
        view.select_version(2, Modifiers::default(), cx);
        view.select_version(1, Modifiers::secondary_key(cx), cx);
    });
    settle_visual(&mut evolog_cx);
    evolog.read_with(&evolog_cx.cx, |view, _| {
        assert_eq!(view.selected_version_indices(), vec![1, 2]);
        assert_eq!(view.selected_diff_path(), Some("wip1.txt"));
    });
    assert!(
        evolog_cx.debug_bounds("evolog-compare-banner").is_some(),
        "selected endpoints should be identified above the diff"
    );
    let before_reverse = evolog
        .read_with(&evolog_cx.cx, |view, _| view.selected_endpoints())
        .expect("selected endpoints");
    let reverse = evolog_cx
        .debug_bounds("evolog-compare-reverse")
        .expect("reverse comparison button");
    evolog_cx.simulate_click(reverse.center(), Modifiers::default());
    settle_visual(&mut evolog_cx);
    evolog.read_with(&evolog_cx.cx, |view, _| {
        assert_eq!(
            view.selected_endpoints(),
            Some((before_reverse.1.clone(), before_reverse.0.clone()))
        );
        assert_eq!(view.selected_diff_path(), Some("wip1.txt"));
    });

    let row = evolog_cx
        .debug_bounds(selector(format!("evolog-row-{}", before_reverse.0)))
        .expect("version row");
    evolog_cx.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::default());
    settle_visual(&mut evolog_cx);
    let restore = evolog_cx
        .debug_bounds("evolog-context-copy-restore")
        .expect("restore context menu item");
    evolog_cx.simulate_click(restore.center(), Modifiers::default());
    assert_eq!(
        evolog_cx
            .cx
            .read_from_clipboard()
            .and_then(|item| item.text()),
        Some(format!(
            "jj restore --from {} --into {working_copy}",
            before_reverse.0
        ))
    );

    let version_id = evolog_cx
        .debug_bounds(selector(format!("commit-{}", before_reverse.0)))
        .expect("version id");
    evolog_cx.simulate_click(version_id.center(), Modifiers::default());
    settle_visual(&mut evolog_cx);
    evolog.read_with(&evolog_cx.cx, |view, _| {
        assert_eq!(view.selected_version_indices(), vec![2]);
    });

    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    evolog.update(&mut evolog_cx.cx, |view, cx| {
        view.select_version(3, shift, cx);
    });
    settle_visual(&mut evolog_cx);
    evolog.read_with(&evolog_cx.cx, |view, _| {
        assert_eq!(view.selected_version_indices(), vec![2, 3]);
    });
}

fn open_image_comparison(cx: &mut TestAppContext) -> (LinearFixture, VisualTestContext) {
    let fixture = LinearFixture::build();
    snapshot_image(&fixture, "docs/apple-touch-icon.png");
    snapshot_image(&fixture, "docs/imgs/home.png");
    let mut evolog_cx = open_evolog(&fixture, cx);
    let evolog = evolog_view(&evolog_cx);
    evolog.update(&mut evolog_cx.cx, |view, cx| {
        view.select_version(1, Modifiers::default(), cx);
    });
    settle_visual(&mut evolog_cx);
    (fixture, evolog_cx)
}

#[gpui::test]
fn evolog_image_comparison_resizes_and_resets(cx: &mut TestAppContext) {
    let (_fixture, mut evolog_cx) = open_image_comparison(cx);

    assert!(
        evolog_cx.debug_bounds("image-preview-pane").is_some(),
        "image interdiff should use the image renderer"
    );
    let before = pane_width(&mut evolog_cx, "image-before-column");
    let after = pane_width(&mut evolog_cx, "image-after-column");
    assert!((before - after).abs() < 1.);
    drag_handle(&mut evolog_cx, "image-comparison-divider", 40.);
    assert!((pane_width(&mut evolog_cx, "image-before-column") - before - 40.).abs() < 1.);
    let start = evolog_cx
        .debug_bounds("image-comparison-divider")
        .unwrap()
        .center();
    let end = gpui::point(start.x - gpui::px(80.), start.y);
    evolog_cx.simulate_event(gpui::MouseDownEvent {
        position: start,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    evolog_cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    evolog_cx.simulate_event(gpui::MouseUpEvent {
        position: end,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    settle_visual(&mut evolog_cx);
    let resized_after = pane_width(&mut evolog_cx, "image-after-column");
    assert!(
        (resized_after - after - 40.).abs() < 1.,
        "second drag: {after} -> {resized_after}"
    );

    let divider = evolog_cx.debug_bounds("image-comparison-divider").unwrap();
    evolog_cx.simulate_event(gpui::MouseDownEvent {
        position: divider.center(),
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    evolog_cx.simulate_event(gpui::MouseUpEvent {
        position: divider.center(),
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    settle_visual(&mut evolog_cx);
    assert!((pane_width(&mut evolog_cx, "image-before-column") - before).abs() < 1.);

    drag_handle(&mut evolog_cx, "image-comparison-divider", 2000.);
    let wide = pane_width(&mut evolog_cx, "image-before-column");
    let narrow = pane_width(&mut evolog_cx, "image-after-column");
    assert!((wide / (wide + narrow) - 0.9).abs() < 0.01);
}

fn double_click(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
    cx.simulate_event(gpui::MouseDownEvent {
        position,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    settle_visual(cx);
}

#[gpui::test]
fn image_comparison_swipe_keeps_unequal_layers_aligned(cx: &mut TestAppContext) {
    let (_fixture, mut cx) = open_image_comparison(cx);
    click(&mut cx, "image-mode-swipe");
    let before = cx.debug_bounds("image-overlay-old").unwrap();
    let after = cx.debug_bounds("image-overlay-new").unwrap();
    assert_eq!(before.origin, after.origin);
    let divider = cx.debug_bounds("image-swipe-handle").unwrap();
    drag_handle(&mut cx, "image-swipe-handle", 40.);
    let moved = cx.debug_bounds("image-swipe-handle").unwrap();
    assert!((moved.origin.x - divider.origin.x - gpui::px(40.)).abs() < gpui::px(1.));
    assert_eq!(cx.debug_bounds("image-overlay-old").unwrap(), before);
    assert_eq!(cx.debug_bounds("image-overlay-new").unwrap(), after);
    click(&mut cx, "image-swipe-handle");
    keys(&mut cx, "left");
    assert!(cx.debug_bounds("image-swipe-handle").unwrap().origin.x < moved.origin.x);
    double_click(
        &mut cx,
        divider.center() - gpui::point(gpui::px(50.), gpui::px(0.)),
    );
    let old = cx.debug_bounds("image-overlay-old").unwrap();
    let new = cx.debug_bounds("image-overlay-new").unwrap();
    assert_eq!(old.origin, new.origin);
    assert!((old.size.width / before.size.width - 2.).abs() < 0.02);
    assert!((new.size.width / after.size.width - 2.).abs() < 0.02);
    let frame = cx.debug_bounds("image-preview-pane").unwrap();
    drag_handle(&mut cx, "image-swipe-handle", 2000.);
    assert!(
        (cx.debug_bounds("image-swipe-handle").unwrap().center().x - frame.right()).abs()
            < gpui::px(2.)
    );
    keys(&mut cx, "left");
    drag_handle(&mut cx, "image-swipe-handle", -2000.);
    assert!(
        (cx.debug_bounds("image-swipe-handle").unwrap().center().x - frame.left()).abs()
            < gpui::px(2.)
    );
}

#[gpui::test]
fn image_comparison_adjusts_onion_skin_opacity(cx: &mut TestAppContext) {
    let (_fixture, mut cx) = open_image_comparison(cx);
    click(&mut cx, "image-mode-onion-skin");
    assert!(cx.debug_bounds("image-overlay-new").is_some());
    let slider = cx.debug_bounds("image-opacity-slider").unwrap();
    drag_handle(&mut cx, "image-opacity-slider", -30.);
    assert!(cx.debug_bounds("image-opacity-slider").unwrap().origin.x < slider.origin.x);
    click(&mut cx, "image-mode-swipe");
    assert!(cx.debug_bounds("image-opacity-slider").is_none());
}

#[gpui::test]
fn image_comparison_zooms_and_pans_both_panes_together(cx: &mut TestAppContext) {
    let (_fixture, mut evolog_cx) = open_image_comparison(cx);

    let fit_old = evolog_cx.debug_bounds("image-zoom-old").unwrap();
    let fit_new = evolog_cx.debug_bounds("image-zoom-new").unwrap();
    double_click(&mut evolog_cx, fit_old.center());
    let zoomed_old = evolog_cx.debug_bounds("image-zoom-old").unwrap();
    let zoomed_new = evolog_cx.debug_bounds("image-zoom-new").unwrap();
    assert!(
        (zoomed_old.size.width / fit_old.size.width - 2.).abs() < 0.01,
        "{zoomed_old:?}"
    );
    assert!(
        (zoomed_new.size.width / fit_new.size.width - 2.).abs() < 0.01,
        "{zoomed_new:?}"
    );

    scroll_wheel(&mut evolog_cx, fit_old.center(), gpui::px(-40.));
    let panned_old = evolog_cx.debug_bounds("image-zoom-old").unwrap();
    let panned_new = evolog_cx.debug_bounds("image-zoom-new").unwrap();
    assert!(panned_old.origin.y < zoomed_old.origin.y);
    assert!(
        ((panned_old.origin.y - zoomed_old.origin.y) - (panned_new.origin.y - zoomed_new.origin.y))
            .abs()
            < gpui::px(1.)
    );

    let outside = gpui::point(panned_old.center().x, fit_old.origin.y - gpui::px(20.));
    evolog_cx.simulate_mouse_down(outside, MouseButton::Left, Modifiers::default());
    for dy in [30., 60.] {
        evolog_cx.simulate_mouse_move(
            gpui::point(outside.x, outside.y - gpui::px(dy)),
            MouseButton::Left,
            Modifiers::default(),
        );
    }
    evolog_cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::default());
    settle_visual(&mut evolog_cx);
    assert_eq!(
        evolog_cx.debug_bounds("image-zoom-old").unwrap(),
        panned_old
    );

    double_click(&mut evolog_cx, fit_new.center());
    assert_eq!(evolog_cx.debug_bounds("image-zoom-old").unwrap(), fit_old);
    assert_eq!(evolog_cx.debug_bounds("image-zoom-new").unwrap(), fit_new);
}

#[gpui::test]
fn evolog_pane_widths_survive_version_switch_and_reopen(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-m", "described"]);
    for index in 0..3 {
        snapshot_working_copy(&fixture, &format!("version {index}\n"));
    }
    let (repo_view, repo_cx) = open_fixture(&fixture, cx);
    let mut evolog_cx = show_evolog(&repo_view, repo_cx);
    click_hide_toggle(&mut evolog_cx);

    let entry_initial = pane_width(&mut evolog_cx, "evolog-entry-list");
    drag_handle(&mut evolog_cx, "operation-log-resize-handle", -60.);
    let entry_resized = pane_width(&mut evolog_cx, "evolog-entry-list");
    assert!(
        entry_resized > entry_initial + 50.,
        "drag should widen the entry list: {entry_initial} -> {entry_resized}"
    );

    let evolog = evolog_view(&evolog_cx);
    select_version(&evolog, &mut evolog_cx, 1);
    let file_initial = pane_width(&mut evolog_cx, "file-column");
    drag_handle(&mut evolog_cx, "file-column-resize-handle", 40.);
    let file_resized = pane_width(&mut evolog_cx, "file-column");
    assert!(
        file_resized > file_initial + 30.,
        "drag should widen the file list: {file_initial} -> {file_resized}"
    );

    select_version(&evolog, &mut evolog_cx, 2);
    assert_eq!(
        pane_width(&mut evolog_cx, "evolog-entry-list"),
        entry_resized
    );
    assert_eq!(pane_width(&mut evolog_cx, "file-column"), file_resized);

    let toggle = evolog_cx.debug_bounds("status-last-op").unwrap();
    evolog_cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(repo_cx);
    let mut reopened_cx = show_evolog(&repo_view, repo_cx);
    click_hide_toggle(&mut reopened_cx);
    assert_eq!(
        pane_width(&mut reopened_cx, "evolog-entry-list"),
        entry_resized
    );
    select_version(&evolog_view(&reopened_cx), &mut reopened_cx, 1);
    assert_eq!(pane_width(&mut reopened_cx, "file-column"), file_resized);
}

#[gpui::test]
fn evolog_restore_version_replaces_working_copy_tree(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-m", "described"]);
    for index in 0..4 {
        snapshot_working_copy(&fixture, &format!("version {index}\n"));
    }

    let (repo_view, repo_cx) = open_fixture(&fixture, cx);
    let mut evolog_cx = show_evolog(&repo_view, repo_cx);
    click_hide_toggle(&mut evolog_cx);
    let evolog = evolog_view(&evolog_cx);

    evolog.update(&mut evolog_cx.cx, |view, cx| {
        view.select_version(2, Modifiers::default(), cx);
    });
    settle_visual(&mut evolog_cx);
    let older = evolog
        .read_with(&evolog_cx.cx, |view, _| view.selected_endpoints())
        .expect("selected endpoints")
        .0;

    let row = evolog_cx
        .debug_bounds(selector(format!("evolog-row-{older}")))
        .expect("older version row");
    evolog_cx.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::default());
    settle_visual(&mut evolog_cx);
    let restore = evolog_cx
        .debug_bounds("evolog-context-restore")
        .expect("restore menu item");
    evolog_cx.simulate_click(restore.center(), Modifiers::default());
    settle_visual(&mut evolog_cx);

    assert_eq!(
        std::fs::read_to_string(fixture.path.join("wip1.txt")).expect("read restored file"),
        "version 1\n"
    );
    evolog.read_with(&evolog_cx.cx, |view, _| {
        assert!(
            view.selected_endpoints().is_none(),
            "the restored version matches the latest, so its comparison must not survive"
        );
    });
}

#[gpui::test]
fn evolog_follows_files_and_offers_a_comparison_file_picker(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-m", "before edits"]);
    std::fs::write(fixture.path.join("wip2.txt"), "second edit").unwrap();
    snapshot_working_copy(&fixture, "first edit");
    let mut cx = open_evolog(&fixture, cx);
    let evolog = evolog_view(&cx);
    select_version(&evolog, &mut cx, 1);
    click(&mut cx, "evolog-compare-files");
    click(&mut cx, "evolog-file-wip2.txt");
    assert!(cx.debug_bounds("evolog-file-list").is_none());
    evolog.read_with(&cx.cx, |view, _| {
        assert_eq!(view.selected_diff_path(), Some("wip2.txt"))
    });
    click(&mut cx, "file-row-1");
    click(&mut cx, "file-row-0");
    evolog.read_with(&cx.cx, |view, _| {
        assert_eq!(view.selected_diff_path(), Some("wip1.txt"))
    });
    click(&mut cx, "file-row-1");
    evolog.read_with(&cx.cx, |view, _| {
        assert_eq!(view.selected_diff_path(), Some("wip2.txt"))
    });
}

#[gpui::test]
fn evolog_leaves_comparison_when_file_has_no_version_diff(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-m", "before edits"]);
    snapshot_working_copy(&fixture, "first edit");
    let mut cx = open_evolog(&fixture, cx);
    let evolog = evolog_view(&cx);
    select_version(&evolog, &mut cx, 1);
    assert!(cx.debug_bounds("evolog-compare-banner").is_some());
    click(&mut cx, "file-row-1");
    assert!(cx.debug_bounds("evolog-compare-banner").is_none());
    assert!(cx.debug_bounds("evolog-entry-list").is_some());
}

#[gpui::test]
fn right_click_show_evolution_targets_the_clicked_change(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (view, cx) = open_fixture(&fixture, cx);
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(900.)));
    settle_visual(cx);
    let row = cx.debug_bounds("dag-summary-1").unwrap();
    cx.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::default());
    settle_visual(cx);
    click(cx, "context-menu-Show Evolution…");
    assert_eq!(cx.cx.windows().len(), 1);
    assert!(cx.debug_bounds("evolog-entry-list").is_some());
    assert!(cx.debug_bounds("file-column").is_some());
    view.read_with(cx, |view, cx| {
        assert_eq!(view.view_model().read(cx).selected, Some(1))
    });
}

#[gpui::test]
fn evolution_tracks_dag_selection_and_clears_the_previous_comparison(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-m", "described"]);
    for index in 0..3 {
        snapshot_working_copy(&fixture, &format!("version {index}\n"));
    }
    let (repo, cx) = open_fixture(&fixture, cx);
    let mut cx = show_evolog(&repo, cx);
    let initial = selected_commit_id(&repo, &cx);
    assert!(cx.debug_bounds(COLLAPSED_RUN).is_some());
    click_hide_toggle(&mut cx);
    select_version(&evolog_view(&cx), &mut cx, 1);
    assert!(cx.debug_bounds("evolog-compare-banner").is_some());
    click(&mut cx, "dag-summary-1");
    let next = selected_commit_id(&repo, &cx);
    assert_ne!(initial, next);
    assert!(
        cx.debug_bounds(selector(format!("evolog-row-{next}")))
            .is_some()
    );
    assert!(cx.debug_bounds("evolog-compare-banner").is_none());
    click(&mut cx, "dag-summary-0");
    assert!(
        cx.debug_bounds(selector(format!("evolog-row-{initial}")))
            .is_some()
    );
    assert!(cx.debug_bounds(COLLAPSED_RUN).is_none());
}

fn open_comparison(
    fixture: &LinearFixture,
    cx: &mut TestAppContext,
) -> (Entity<RepoWindow>, VisualTestContext) {
    run_jj_in(&fixture.path, &["describe", "-m", "described"]);
    for index in 0..4 {
        snapshot_working_copy(fixture, &format!("version {index}\n"));
    }
    let (repo, cx) = open_focused(fixture, cx);
    let mut cx = show_evolog(&repo, cx);
    let evolog = evolog_view(&cx);
    select_version(&evolog, &mut cx, 1);
    select_version(&evolog, &mut cx, 2);
    (repo, cx)
}

#[gpui::test]
fn a_new_snapshot_keeps_the_comparison_and_its_expanded_run(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (repo, mut cx) = open_comparison(&fixture, cx);
    let evolog = evolog_view(&cx);
    let (from, to) = evolog
        .read_with(&cx.cx, |view, _| view.selected_endpoints())
        .unwrap();

    snapshot_working_copy(&fixture, "version 9\n");
    repo.update(&mut cx, |view, cx| {
        view.view_model().update(cx, |vm, cx| vm.refresh(false, cx))
    });
    settle_visual(&mut cx);

    let latest = selected_commit_id(&repo, &cx);
    assert_ne!(latest, to);
    evolog.read_with(&cx.cx, |view, _| {
        assert_eq!(
            view.selected_endpoints(),
            Some((from.clone(), latest.clone()))
        );
        assert_eq!(view.selected_version_indices(), vec![3]);
        assert_eq!(view.selected_diff_path(), Some("wip1.txt"));
    });
    assert!(cx.debug_bounds("evolog-compare-banner").is_some());
    for version in [from, latest] {
        assert!(
            cx.debug_bounds(selector(format!("evolog-row-{version}")))
                .is_some()
        );
    }
}

#[gpui::test]
fn find_stays_closed_while_versions_are_compared(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (repo, mut cx) = open_comparison(&fixture, cx);
    repo.update(&mut cx, |view, cx| view.open_find(cx));
    settle_visual(&mut cx);
    keys(&mut cx, "escape");
    assert!(
        cx.debug_bounds("evolog-entry-list").is_none(),
        "Escape closed a find bar that was never drawn"
    );
}

#[gpui::test]
fn versions_cannot_be_picked_under_diff_edit(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-m", "before edits"]);
    snapshot_working_copy(&fixture, "first edit");
    let (repo, cx) = open_focused(&fixture, cx);
    let mut cx = show_evolog(&repo, cx);
    let versions = jayjay_core::Repo::open(&fixture.path)
        .unwrap()
        .evolog("@")
        .unwrap();
    let version = selector(format!("evolog-row-{}", versions[1].commit_id.id));
    let evolog = evolog_view(&cx);
    let picked = |cx: &VisualTestContext| {
        evolog.read_with(&cx.cx, |view, _| view.selected_version_indices())
    };

    repo.update(&mut cx, |view, cx| view.enter_diff_edit(cx));
    settle_visual(&mut cx);
    click(&mut cx, version);
    assert!(picked(&cx).is_empty());

    repo.update(&mut cx, |view, cx| view.exit_diff_edit(cx));
    settle_visual(&mut cx);
    click(&mut cx, version);
    assert_eq!(picked(&cx), vec![1]);
}

fn selected_change_index(repo: &Entity<RepoWindow>, cx: &VisualTestContext) -> Option<usize> {
    repo.read_with(&cx.cx, |view, cx| view.view_model().read(cx).selected)
}

fn press(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    settle_visual(cx);
}

#[gpui::test]
fn keys_in_the_evolution_list_leave_the_graph_alone(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (repo, cx) = open_focused(&fixture, cx);
    let mut cx = show_evolog(&repo, cx);
    press(&mut cx, "down");
    assert_eq!(selected_change_index(&repo, &cx), Some(0));

    cx.dispatch_action(ToggleOperationLog);
    settle_visual(&mut cx);
    assert!(cx.debug_bounds("evolog-entry-list").is_none());
    press(&mut cx, "down");
    assert_eq!(selected_change_index(&repo, &cx), Some(1));
}

#[gpui::test]
fn escape_in_the_graph_closes_evolution_and_keeps_the_graph_focused(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (repo, cx) = open_focused(&fixture, cx);
    let mut cx = show_evolog(&repo, cx);
    click(&mut cx, "dag-summary-1");
    press(&mut cx, "escape");
    assert!(cx.debug_bounds("evolog-entry-list").is_none());
    press(&mut cx, "up");
    assert_eq!(selected_change_index(&repo, &cx), Some(0));
}

#[gpui::test]
fn an_open_version_menu_holds_help_tags_back(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let mut cx = open_evolog(&fixture, cx);
    let refresh = cx
        .debug_bounds("toolbar-refresh")
        .expect("refresh")
        .center();
    let hover_refresh = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_move(refresh, None, Modifiers::default());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        settle_visual(cx);
    };
    hover_refresh(&mut cx);
    assert!(cx.debug_bounds("help-tag").is_some());

    let versions = cx
        .debug_bounds("evolog-entry-list")
        .expect("version list")
        .origin;
    let first_row = versions + gpui::point(gpui::px(40.), gpui::px(10.));
    cx.simulate_mouse_down(first_row, MouseButton::Right, Modifiers::default());
    settle_visual(&mut cx);
    assert!(cx.debug_bounds("evolog-context-copy-restore").is_some());

    hover_refresh(&mut cx);
    assert!(cx.debug_bounds("evolog-context-copy-restore").is_some());
    assert!(cx.debug_bounds("help-tag").is_none());
}
