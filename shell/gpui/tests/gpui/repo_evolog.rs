use crate::harness::*;
use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, WindowHandle};
use jayjay_gpui::repo::RepoWindow;
use jayjay_gpui::ui::context_menu::ContextAction;
use jayjay_gpui::windows::evolog::EvologView;
use jj_test::{LinearFixture, run_jj_in};

fn open_evolog(fixture: &LinearFixture, cx: &mut TestAppContext) -> VisualTestContext {
    let (view, repo_cx) = open_fixture(fixture, cx);
    show_evolog(&view, repo_cx)
}

fn show_evolog(view: &Entity<RepoWindow>, repo_cx: &mut VisualTestContext) -> VisualTestContext {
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
    let window = repo_cx
        .cx
        .windows()
        .into_iter()
        .find(|window| window.downcast::<EvologView>().is_some())
        .expect("evolog window");
    let mut evolog_cx = VisualTestContext::from_window(window, &repo_cx.cx);
    settle_visual(&mut evolog_cx);
    evolog_cx
}

fn evolog_window(cx: &VisualTestContext) -> WindowHandle<EvologView> {
    cx.cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<EvologView>())
        .expect("evolog window")
}

#[gpui::test]
fn evolog_uses_the_global_font_size(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let mut evolog_cx = open_evolog(&fixture, cx);
    let before = rendered_height(&mut evolog_cx, "evolog-title");

    zoom_to_max(&mut evolog_cx);

    let after = rendered_height(&mut evolog_cx, "evolog-title");
    assert!(
        after > before,
        "global zoom should increase the Evolog title from {before:?}, got {after:?}"
    );
}

fn select_version(evolog: &WindowHandle<EvologView>, cx: &mut VisualTestContext, index: usize) {
    evolog
        .update(&mut cx.cx, |view, _, cx| {
            view.select_version(index, Modifiers::default(), cx);
        })
        .expect("select version");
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
    let evolog = evolog_window(&evolog_cx);

    evolog
        .update(&mut evolog_cx.cx, |view, _, cx| {
            view.select_version(2, Modifiers::default(), cx);
            view.select_version(1, Modifiers::secondary_key(cx), cx);
        })
        .expect("select versions");
    settle_visual(&mut evolog_cx);
    evolog
        .read_with(&evolog_cx.cx, |view, _| {
            assert_eq!(view.selected_version_indices(), vec![1, 2]);
            assert_eq!(view.selected_diff_path(), Some("wip1.txt"));
        })
        .expect("read selected versions");
    assert!(
        evolog_cx.debug_bounds("evolog-compare-banner").is_some(),
        "selected endpoints should be identified above the diff"
    );
    let before_reverse = evolog
        .read_with(&evolog_cx.cx, |view, _| view.selected_endpoints())
        .expect("read endpoints")
        .expect("selected endpoints");
    let reverse = evolog_cx
        .debug_bounds("evolog-compare-reverse")
        .expect("reverse comparison button");
    evolog_cx.simulate_click(reverse.center(), Modifiers::default());
    settle_visual(&mut evolog_cx);
    evolog
        .read_with(&evolog_cx.cx, |view, _| {
            assert_eq!(
                view.selected_endpoints(),
                Some((before_reverse.1.clone(), before_reverse.0.clone()))
            );
            assert_eq!(view.selected_diff_path(), Some("wip1.txt"));
        })
        .expect("read reversed endpoints");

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
    evolog
        .read_with(&evolog_cx.cx, |view, _| {
            assert_eq!(view.selected_version_indices(), vec![2]);
        })
        .expect("select version through its id");

    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    evolog
        .update(&mut evolog_cx.cx, |view, _, cx| {
            view.select_version(3, shift, cx);
        })
        .expect("extend selection");
    settle_visual(&mut evolog_cx);
    evolog
        .read_with(&evolog_cx.cx, |view, _| {
            assert_eq!(view.selected_version_indices(), vec![2, 3]);
        })
        .expect("read endpoint selection");
}

fn open_image_comparison(cx: &mut TestAppContext) -> (LinearFixture, VisualTestContext) {
    let fixture = LinearFixture::build();
    snapshot_image(&fixture, "docs/apple-touch-icon.png");
    snapshot_image(&fixture, "docs/imgs/home.png");
    let mut evolog_cx = open_evolog(&fixture, cx);
    let evolog = evolog_window(&evolog_cx);
    evolog
        .update(&mut evolog_cx.cx, |view, _, cx| {
            view.select_version(1, Modifiers::default(), cx);
        })
        .expect("select image version");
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
    double_click(&mut cx, divider.center());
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
    drag_handle(&mut evolog_cx, "evolog-entry-list-resize-handle", 60.);
    let entry_resized = pane_width(&mut evolog_cx, "evolog-entry-list");
    assert!(
        entry_resized > entry_initial + 50.,
        "drag should widen the entry list: {entry_initial} -> {entry_resized}"
    );

    let evolog = evolog_window(&evolog_cx);
    select_version(&evolog, &mut evolog_cx, 1);
    let file_initial = pane_width(&mut evolog_cx, "evolog-file-list");
    drag_handle(&mut evolog_cx, "evolog-file-list-resize-handle", 40.);
    let file_resized = pane_width(&mut evolog_cx, "evolog-file-list");
    assert!(
        file_resized > file_initial + 30.,
        "drag should widen the file list: {file_initial} -> {file_resized}"
    );

    select_version(&evolog, &mut evolog_cx, 2);
    assert_eq!(
        pane_width(&mut evolog_cx, "evolog-entry-list"),
        entry_resized
    );
    assert_eq!(pane_width(&mut evolog_cx, "evolog-file-list"), file_resized);

    evolog
        .update(&mut evolog_cx.cx, |_, window, _| window.remove_window())
        .expect("close evolog");
    settle_visual(repo_cx);
    let mut reopened_cx = show_evolog(&repo_view, repo_cx);
    click_hide_toggle(&mut reopened_cx);
    assert_eq!(
        pane_width(&mut reopened_cx, "evolog-entry-list"),
        entry_resized
    );
    select_version(&evolog_window(&reopened_cx), &mut reopened_cx, 1);
    assert_eq!(
        pane_width(&mut reopened_cx, "evolog-file-list"),
        entry_resized,
        "the file list should start from the shared pane width, not its own last drag"
    );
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
    let evolog = evolog_window(&evolog_cx);

    evolog
        .update(&mut evolog_cx.cx, |view, _, cx| {
            view.select_version(2, Modifiers::default(), cx);
        })
        .expect("select older version");
    settle_visual(&mut evolog_cx);
    let older = evolog
        .read_with(&evolog_cx.cx, |view, _| view.selected_endpoints())
        .expect("read endpoints")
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
    evolog
        .read_with(&evolog_cx.cx, |view, _| {
            assert!(
                view.selected_endpoints().is_none(),
                "the restored version shifts every index, so the old comparison must not survive"
            );
        })
        .expect("read endpoints after restore");
}
