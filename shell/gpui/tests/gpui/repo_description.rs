use crate::harness::{
    click, clipboard_text, focus_view, install_test_globals, keys, load_selected_change_files,
    open_fixture, open_repo, rendered_height, selected_commit_id, settle_visual, zoom_to_max,
};
use gpui::{
    Entity, Focusable, Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, TouchPhase, VisualContext, VisualTestContext, point, px, size,
};
use jayjay_gpui::app::config;
use jayjay_gpui::repo::{FocusStop, RepoWindow};
use jj_test::{LinearFixture, run_jj_in};

#[gpui::test]
fn description_fits_content_and_scrolls_above_the_cap(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let wrapped = format!("Wrapped {}", "description text ".repeat(8));
    let long = format!("Long\n{}End", "description line\n".repeat(100));
    for (rev, message) in [
        ("subject(\"initial\")", "Short"),
        (
            "subject(\"add hello\")",
            "Multiline\nsecond line\nthird line",
        ),
        ("main", wrapped.as_str()),
        ("@", long.as_str()),
    ] {
        run_jj_in(&fixture.path, &["describe", "-r", rev, "-m", message]);
    }
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    cx.simulate_resize(size(px(1600.), px(1000.)));
    select(&view, cx, "Short");
    let short = rendered_height(cx, "detail-description");
    assert!(short > px(0.) && short < px(46.));
    assert!(
        cx.debug_bounds("description-expansion").is_some(),
        "the expansion toggle shows for any selected change"
    );

    select(&view, cx, "Multiline");
    let multiline = rendered_height(cx, "detail-description");
    assert!(multiline > short);
    let line = rendered_height(cx, "description-body");

    select(&view, cx, "Wrapped");
    let wide = rendered_height(cx, "detail-description");
    cx.simulate_resize(size(px(1080.), px(1000.)));
    settle_visual(cx);
    let narrow = rendered_height(cx, "detail-description");
    assert!(
        narrow > wide,
        "wrapping must grow the description: {wide:?} -> {narrow:?}"
    );
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle_visual(cx);

    select(&view, cx, "Long");
    let viewport = cx.debug_bounds("description-body").unwrap();
    assert_eq!(viewport.size.height, line);
    assert_body_scrolls(cx, viewport.center());
    assert_eq!(rendered_height(cx, "description-body"), line);

    let diff_top = cx.debug_bounds("diff-content-row-0").unwrap().origin.y;
    click(cx, "description-expansion");
    let expanded = cx.debug_bounds("description-body").unwrap();
    assert_panel_text_height(cx, 1000., line);
    assert!(rendered_height(cx, "file-row-0") > px(0.));
    assert!(cx.debug_bounds("description-panel").is_some());
    assert!(
        expanded.bottom() > diff_top,
        "a description that overflows the header opens over the diff"
    );
    assert_eq!(
        cx.debug_bounds("diff-content-row-0").unwrap().origin.y,
        diff_top
    );
    assert_body_scrolls(cx, expanded.center());
    assert_panel_text_height(cx, 1000., line);
    click(cx, "description-expansion");
    assert_eq!(rendered_height(cx, "description-body"), line);
    click(cx, "description-expansion");
    assert_panel_text_height(cx, 1000., line);

    view.update_in(cx, |view, _, cx| {
        view.view_model().update(cx, |vm, cx| {
            let change = std::sync::Arc::make_mut(&mut vm.graph.changes)
                .iter_mut()
                .find(|change| change.description.starts_with("Long"))
                .unwrap();
            change.commit_id.short_len += 1;
            cx.notify();
        });
    });
    settle_visual(cx);
    assert_panel_text_height(cx, 1000., line);

    run_jj_in(
        &fixture.path,
        &[
            "describe",
            "-r",
            "@",
            "-m",
            &format!("Long rewritten\n{}", "body\n".repeat(100)),
        ],
    );
    view.update_in(cx, |view, _, cx| {
        view.view_model().update(cx, |vm, cx| vm.refresh(false, cx));
    });
    settle_visual(cx);
    assert_panel_text_height(cx, 1000., line);

    select(&view, cx, "Wrapped");
    assert!(
        cx.debug_bounds("description-body").is_none(),
        "a title-only description renders no body section"
    );
    let title_y = cx.debug_bounds("description-title").unwrap().origin.y;
    let block_y = cx.debug_bounds("detail-description").unwrap().origin.y;
    assert!(
        title_y - block_y <= px(8.),
        "switching changes keeps the title at the top"
    );

    select(&view, cx, "Short");
    assert_eq!(rendered_height(cx, "detail-description"), short);
    zoom_to_max(cx);
    assert!(rendered_height(cx, "detail-description") > short);
    select(&view, cx, "Multiline");
    let zoomed_line = rendered_height(cx, "description-body");
    select(&view, cx, "Long");
    assert_eq!(rendered_height(cx, "description-body"), zoomed_line);
    let viewport = cx.debug_bounds("description-body").unwrap();
    assert_eq!(
        cx.debug_bounds("description-text").unwrap().origin.y,
        viewport.origin.y,
        "navigation should start at the body's top"
    );
}

fn assert_body_scrolls(cx: &mut VisualTestContext, position: Point<Pixels>) {
    let title_before = cx.debug_bounds("description-title").unwrap();
    let before = cx.debug_bounds("description-text").unwrap().origin.y;
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-300.))),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    settle_visual(cx);
    assert!(cx.debug_bounds("description-text").unwrap().origin.y < before);
    assert_eq!(cx.debug_bounds("description-title").unwrap(), title_before);
}

fn set_font_sizes(cx: &mut VisualTestContext, interface: f32, code: f32) {
    let sizes = format!("interface_font_size = {interface:.1}\ncode_font_size = {code:.1}\n");
    let config = toml::from_str(&sizes).expect("font sizes");
    cx.cx
        .update(|cx| config::update(cx, |current| *current = config));
    settle_visual(cx);
}

fn assert_panel_text_height(cx: &mut VisualTestContext, window_height: f32, line: Pixels) {
    let toolbar = if cfg!(target_os = "macos") { 52. } else { 44. };
    let menu_bar = cx
        .debug_bounds("app-menu-bar")
        .map_or(0., |bounds| f32::from(bounds.size.height));
    let cap = (window_height - menu_bar - toolbar) * 0.6;
    let actual = f32::from(rendered_height(cx, "description-body"));
    let line = f32::from(line);
    assert!(
        actual <= cap + 0.5 && actual > cap - line,
        "description-body: expected whole lines of {line}px just under a {cap}px cap, got {actual}px"
    );
}

#[gpui::test]
fn auto_expand_description_opens_long_messages_expanded(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let long = format!("Long\n{}End", "description line\n".repeat(100));
    let other = format!("Other\n{}End", "description line\n".repeat(100));
    run_jj_in(&fixture.path, &["describe", "-r", "@", "-m", &long]);
    run_jj_in(
        &fixture.path,
        &["describe", "-r", "subject(\"add feature\")", "-m", &other],
    );
    install_test_globals(cx);
    cx.update(|cx| {
        config::update(cx, |c| c.diff.auto_expand_description = true);
    });
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    cx.simulate_resize(size(px(1600.), px(1000.)));
    select(&view, cx, "Long");
    let toggle = cx
        .debug_bounds("description-expansion")
        .expect("long description can collapse");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    let line = rendered_height(cx, "description-body");
    let toggle = cx.debug_bounds("description-expansion").unwrap();
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert_panel_text_height(cx, 1000., line);

    select(&view, cx, "Other");
    assert_panel_text_height(cx, 1000., line);

    select(&view, cx, "add hello");
    assert!(
        cx.debug_bounds("description-expansion").is_some(),
        "the expansion toggle shows even when the body fits"
    );

    select(&view, cx, "Other");
    view.update_in(cx, |_, _, cx| {
        config::update(cx, |c| c.diff.auto_expand_description = false);
    });
    settle_visual(cx);
    assert_eq!(rendered_height(cx, "description-body"), line);
    view.update_in(cx, |_, _, cx| {
        config::update(cx, |c| c.diff.auto_expand_description = true);
    });
    settle_visual(cx);
    assert_panel_text_height(cx, 1000., line);
    cx.simulate_resize(size(px(1600.), px(600.)));
    settle_visual(cx);
    assert_panel_text_height(cx, 600., line);
}

#[gpui::test]
fn description_dialog_keeps_working_copy_draft_and_saves_summary_and_body(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(
        &fixture.path,
        &[
            "describe",
            "-r",
            "subject(\"add hello\")",
            "-m",
            "Editable summary\n    Editable body",
        ],
    );
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    let (working_copy_id, change_count) = view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        (
            vm.graph
                .changes
                .iter()
                .find(|change| change.is_working_copy)
                .unwrap()
                .change_id
                .id
                .clone(),
            vm.graph.changes.len(),
        )
    });
    view.update_in(cx, |view, _, cx| {
        view.summary_input()
            .update(cx, |input, cx| input.set_text("Keep WIP summary", cx));
        view.description_input()
            .update(cx, |input, cx| input.set_text("Keep WIP body", cx));
    });
    let (summary, body) = view.read_with(cx, |view, _| {
        (
            view.summary_input().clone(),
            view.description_input().clone(),
        )
    });
    assert_tab_cycles_between(cx, &summary, &body);
    select(&view, cx, "Editable summary");
    let original = view.read_with(cx, |view, cx| {
        view.view_model()
            .read(cx)
            .selected_change()
            .unwrap()
            .description
            .clone()
    });
    let pencil = cx.debug_bounds("edit-description").unwrap();
    cx.simulate_click(pencil.center(), Modifiers::default());
    settle_visual(cx);
    let summary = view.read_with(cx, |view, _| view.text_modal_input().unwrap());
    cx.focus(&summary);
    keys(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, cx| view
            .view_model()
            .read(cx)
            .selected_change()
            .unwrap()
            .description
            .clone()),
        original
    );
    let pencil = cx.debug_bounds("edit-description").unwrap();
    cx.simulate_click(pencil.center(), Modifiers::default());
    settle_visual(cx);
    let (summary, body) = editable_description(&view, cx);
    assert_tab_cycles_between(cx, &summary, &body);
    summary.update(cx, |input, cx| input.set_text("Cancelled summary", cx));
    body.update(cx, |input, cx| input.set_text("Cancelled body", cx));
    let cancel = cx.debug_bounds("text-modal-cancel").unwrap();
    cx.simulate_click(cancel.center(), Modifiers::default());
    settle_visual(cx);

    cx.simulate_click(pencil.center(), Modifiers::default());
    settle_visual(cx);
    let (summary, body) = editable_description(&view, cx);
    summary.update(cx, |input, cx| input.set_text("Updated summary", cx));
    body.update(cx, |input, cx| input.set_text("Updated body", cx));
    cx.focus(&body);
    cx.simulate_keystrokes("enter");
    cx.simulate_input("Second body line");
    assert!(view.read_with(cx, |view, _| view.has_text_modal()));
    cx.focus(&summary);
    keys(cx, "enter");
    view.read_with(cx, |view, cx| {
        assert!(!view.has_text_modal());
        let vm = view.view_model().read(cx);
        assert!(vm.error.is_none(), "{:?}", vm.error);
        assert_eq!(
            vm.selected_change().unwrap().description.trim_end(),
            "Updated summary\n\nUpdated body\nSecond body line"
        );
        assert_eq!(
            vm.graph
                .changes
                .iter()
                .find(|change| change.is_working_copy)
                .unwrap()
                .change_id
                .id,
            working_copy_id
        );
        assert_eq!(vm.graph.changes.len(), change_count);
        assert_eq!(view.summary_input().read(cx).text(), "Keep WIP summary");
        assert_eq!(view.description_input().read(cx).text(), "Keep WIP body");
    });
}

#[gpui::test]
fn description_dialog_resizes_within_the_window_and_remembers_its_size(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    cx.simulate_resize(size(px(1400.), px(900.)));
    select(&view, cx, "add hello");
    click(cx, "edit-description");
    let grip = |cx: &mut VisualTestContext| cx.debug_bounds("text-modal-resize").unwrap();
    let drag_to = |cx: &mut VisualTestContext, to: Point<Pixels>| {
        let from = grip(cx).center();
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        settle_visual(cx);
    };
    let start = grip(cx);

    drag_to(cx, start.center() + point(px(60.), px(40.)));
    let grown = grip(cx);
    assert_eq!(grown.origin, start.origin + point(px(60.), px(40.)));

    drag_to(cx, point(px(1399.), px(899.)));
    let capped = grip(cx);
    assert!(capped.origin.x > grown.origin.x && capped.origin.y > grown.origin.y);
    assert!(capped.right() < px(1400.) && capped.bottom() < px(900.));

    drag_to(cx, point(px(1.), px(1.)));
    let smallest = grip(cx);
    assert!(smallest.origin.x < start.origin.x && smallest.origin.y < start.origin.y);

    drag_to(cx, grown.center());
    click(cx, "text-modal-cancel");
    click(cx, "edit-description");
    assert_eq!(grip(cx), grown);

    cx.simulate_resize(size(px(800.), px(500.)));
    settle_visual(cx);
    assert!(grip(cx).right() < px(800.));
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle_visual(cx);
    assert_eq!(
        grip(cx),
        grown,
        "a small window must not overwrite the chosen size"
    );
}

#[gpui::test]
fn empty_description_offers_add_only_for_mutable_history(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(
        &fixture.path,
        &["describe", "-r", "subject(\"add hello\")", "-m", ""],
    );
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    view.update_in(cx, |view, _, cx| {
        let ix = view
            .view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .position(|change| !change.is_working_copy && change.description.trim().is_empty())
            .unwrap();
        view.view_model()
            .update(cx, |vm, cx| vm.select_change(ix, cx));
    });
    settle_visual(cx);
    let add = cx
        .debug_bounds("edit-description")
        .expect("empty mutable description can be added");
    assert!(
        cx.debug_bounds("description-empty").is_some(),
        "the placeholder shows for any empty description"
    );
    assert!(
        cx.debug_bounds("description-expansion").is_some(),
        "the expansion toggle shows even for an empty description"
    );
    cx.simulate_click(add.center(), Modifiers::default());
    settle_visual(cx);
    let (summary, body) = view.read_with(cx, |view, _| {
        (
            view.text_modal_input().unwrap(),
            view.text_modal_body_input().unwrap(),
        )
    });
    assert!(summary.read_with(cx, |input, _| input.text()).is_empty());
    assert!(body.read_with(cx, |input, _| input.text()).is_empty());
    summary.update(cx, |input, cx| input.set_text("Added description", cx));
    view.update_in(cx, |view, _, cx| view.submit_text_modal(cx));
    settle_visual(cx);
    view.read_with(cx, |view, cx| {
        assert_eq!(
            view.view_model()
                .read(cx)
                .selected_change()
                .unwrap()
                .description
                .trim(),
            "Added description"
        );
    });
    assert!(cx.debug_bounds("description-title").is_some());
    assert!(cx.debug_bounds("description-empty").is_none());

    view.update_in(cx, |view, _, cx| {
        view.view_model().update(cx, |vm, cx| {
            let change = std::sync::Arc::make_mut(&mut vm.graph.changes)
                .iter_mut()
                .find(|change| change.description.trim() == "Added description")
                .unwrap();
            change.description.clear();
            change.is_immutable = true;
            cx.notify();
        });
    });
    settle_visual(cx);
    assert!(cx.debug_bounds("description-empty").is_some());
    assert!(cx.debug_bounds("edit-description").is_none());
    assert!(cx.debug_bounds("description-expansion").is_some());
}

#[gpui::test]
fn expansion_toggle_switches_metadata_between_byline_and_card(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    select(&view, cx, "add hello");
    assert!(cx.debug_bounds("detail-metadata").is_some());
    assert!(cx.debug_bounds("detail-card").is_none());

    let toggle = cx
        .debug_bounds("description-expansion")
        .expect("expansion toggle");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("detail-metadata").is_none());
    assert!(cx.debug_bounds("detail-card").is_some());

    let toggle = cx.debug_bounds("description-expansion").unwrap();
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("detail-metadata").is_some());
    assert!(cx.debug_bounds("detail-card").is_none());
}

#[gpui::test]
fn expand_description_is_a_tab_stop_for_an_empty_description(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    focus_view(&view, cx);
    view.read_with(cx, |view, cx| {
        let change = view
            .view_model()
            .read(cx)
            .selected_change()
            .expect("working copy selected");
        assert!(change.description.trim().is_empty());
    });

    for _ in 0..18 {
        if view.read_with(cx, |view, _| view.focused_control())
            == Some(FocusStop::ExpandDescription)
        {
            break;
        }
        keys(cx, "tab");
    }
    assert_eq!(
        view.read_with(cx, |view, _| view.focused_control()),
        Some(FocusStop::ExpandDescription)
    );
    keys(cx, "space");
    assert!(
        cx.debug_bounds("detail-card").is_some(),
        "activating the stop expands the details"
    );
}

fn editable_description(
    view: &Entity<RepoWindow>,
    cx: &mut VisualTestContext,
) -> (
    Entity<jayjay_gpui::ui::text_area::TextArea>,
    Entity<jayjay_gpui::ui::text_area::TextArea>,
) {
    let (summary, body) = view.read_with(cx, |view, _| {
        (
            view.text_modal_input().unwrap(),
            view.text_modal_body_input().unwrap(),
        )
    });
    assert_eq!(
        summary.read_with(cx, |input, _| input.text()),
        "Editable summary"
    );
    assert_eq!(
        body.read_with(cx, |input, _| input.text()),
        "    Editable body"
    );
    (summary, body)
}

fn assert_tab_cycles_between<T: Focusable + 'static>(
    cx: &mut VisualTestContext,
    summary: &Entity<T>,
    body: &Entity<T>,
) {
    cx.focus(summary);
    cx.simulate_keystrokes("tab");
    assert!(cx.update(|window, cx| body.read(cx).focus_handle(cx).is_focused(window)));
    cx.simulate_keystrokes("shift-tab");
    assert!(cx.update(|window, cx| summary.read(cx).focus_handle(cx).is_focused(window)));
}

fn select(view: &Entity<RepoWindow>, cx: &mut VisualTestContext, subject: &str) {
    view.update_in(cx, |view, _, cx| {
        let ix = view
            .view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .position(|change| change.description.starts_with(subject))
            .unwrap();
        view.view_model()
            .update(cx, |vm, cx| vm.select_change(ix, cx));
    });
    settle_visual(cx);
}

#[gpui::test]
fn byline_shows_both_ids_and_drops_the_date_before_the_commit_id(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let (view, cx) = open_fixture(&fixture, cx);
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(800.)));
    settle_visual(cx);
    assert!(cx.debug_bounds("detail-commit-id").is_some());
    assert!(cx.debug_bounds("detail-byline-date").is_some());
    click(cx, "copy-commit-id");
    assert_eq!(clipboard_text(cx), Some(selected_commit_id(&view, cx)));

    let mut commit_without_date = false;
    for width in (500..1600).rev().step_by(20) {
        cx.simulate_resize(gpui::size(gpui::px(width as f32), gpui::px(800.)));
        settle_visual(cx);
        let date = cx.debug_bounds("detail-byline-date").is_some();
        let commit = cx.debug_bounds("detail-commit-id").is_some();
        assert!(
            !date || commit,
            "the commit ID dropped before the date at {width}px"
        );
        commit_without_date |= commit && !date;
    }
    assert!(
        commit_without_date,
        "no width kept the commit ID once the date dropped"
    );
}

#[gpui::test]
fn escape_and_the_shortcut_close_a_description_panel(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let long = format!("Long\n{}End", "description line\n".repeat(100));
    run_jj_in(&fixture.path, &["describe", "-r", "@", "-m", &long]);
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    cx.simulate_resize(size(px(1600.), px(1000.)));
    select(&view, cx, "Long");
    focus_view(&view, cx);
    let toggle = if cfg!(target_os = "macos") {
        "cmd-i"
    } else {
        "ctrl-i"
    };

    keys(cx, toggle);
    assert!(cx.debug_bounds("description-panel").is_some());
    keys(cx, "escape");
    assert!(cx.debug_bounds("description-panel").is_none());

    keys(cx, toggle);
    assert!(cx.debug_bounds("description-panel").is_some());
    keys(cx, toggle);
    assert!(cx.debug_bounds("description-panel").is_none());

    keys(cx, "tab tab");
    assert_eq!(
        view.read_with(cx, |view, _| view.focused_control()),
        Some(FocusStop::TreeToggle)
    );
    keys(cx, toggle);
    assert_eq!(
        view.read_with(cx, |view, _| view.focused_control()),
        Some(FocusStop::ExpandDescription)
    );
    keys(cx, "escape");
    assert!(cx.debug_bounds("description-panel").is_none());

    keys(cx, "space");
    assert!(cx.debug_bounds("description-panel").is_some());
    view.update_in(cx, |view, _, cx| view.open_find(cx));
    settle_visual(cx);
    assert!(cx.debug_bounds("find-bar").is_some());
    assert!(cx.debug_bounds("description-panel").is_none());
    keys(cx, "escape");
    assert!(cx.debug_bounds("description-panel").is_some());

    select(&view, cx, "add hello");
    keys(cx, toggle);
    assert!(cx.debug_bounds("detail-card").is_some());
    assert!(
        cx.debug_bounds("description-panel").is_none(),
        "a short description expands in the header"
    );
}

#[gpui::test]
fn a_panel_keeps_every_detail_in_a_short_window_with_large_text(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let long = format!(
        "A summary that wraps\n{}End",
        "description line\n".repeat(100)
    );
    run_jj_in(&fixture.path, &["describe", "-r", "@", "-m", &long]);
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    cx.simulate_resize(size(px(1000.), px(640.)));
    set_font_sizes(cx, 18., 18.);
    select(&view, cx, "A summary");
    click(cx, "description-expansion");

    let panel = cx.debug_bounds("description-panel").unwrap();
    let card = cx.debug_bounds("detail-card").unwrap();
    let pane = cx.debug_bounds("diff-pane-focus").unwrap();
    assert!(
        panel.bottom() <= pane.bottom() - px(24.),
        "{panel:?} over {pane:?}"
    );
    assert!(card.bottom() <= panel.bottom(), "{card:?} in {panel:?}");
    assert!(rendered_height(cx, "description-body") > px(0.));
}

#[gpui::test]
fn a_panel_beside_its_card_scrolls_to_its_last_line_under_a_long_title(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let long = format!(
        "{}\n\n{}End",
        "A very long title ".repeat(40),
        "description line\n".repeat(100)
    );
    run_jj_in(&fixture.path, &["describe", "-r", "@", "-m", &long]);
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    cx.simulate_resize(size(px(1500.), px(640.)));
    select(&view, cx, "A very long");
    click(cx, "description-expansion");

    let panel = cx.debug_bounds("description-panel").unwrap();
    let body = cx.debug_bounds("description-body").unwrap();
    let card = cx.debug_bounds("detail-card").unwrap();
    assert!(card.left() > body.right());
    assert!(body.bottom() <= panel.bottom(), "{body:?} in {panel:?}");
    assert!(body.size.height > px(0.));
}

#[gpui::test]
fn the_card_moves_below_the_text_when_code_text_is_large(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let message = format!("Medium\n{}End", "description line\n".repeat(20));
    run_jj_in(&fixture.path, &["describe", "-r", "@", "-m", &message]);
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    cx.simulate_resize(size(px(1500.), px(1000.)));
    select(&view, cx, "Medium");
    click(cx, "description-expansion");
    let body = cx.debug_bounds("description-body").unwrap();
    let card = cx.debug_bounds("detail-card").unwrap();
    assert_eq!(card.top(), body.top());
    assert!(card.left() > body.right());
    let commit = cx.debug_bounds("detail-full-commit-id").unwrap();
    assert!(commit.right() < card.right(), "the full ID fits the card");

    set_font_sizes(cx, 12., 20.);
    let body = cx.debug_bounds("description-body").unwrap();
    let card = cx.debug_bounds("detail-card").unwrap();
    assert!(card.top() > body.bottom());
}

#[gpui::test]
fn details_past_the_first_are_copied_from_a_menu(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    run_jj_in(&fixture.path, &["describe", "-r", "@", "-m", "Marked"]);
    run_jj_in(
        &fixture.path,
        &["bookmark", "create", "alpha", "beta", "-r", "@"],
    );
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    select(&view, cx, "Marked");
    click(cx, "description-expansion");
    click(cx, "detail-more-bookmarks");
    keys(cx, "down enter");
    assert_eq!(clipboard_text(cx).as_deref(), Some("beta"));
}

#[gpui::test]
fn details_share_columns_and_end_with_the_diff_actions(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let tall = format!("Tall\n{}End", "description line\n".repeat(20));
    run_jj_in(&fixture.path, &["describe", "-r", "main", "-m", "Short"]);
    run_jj_in(&fixture.path, &["describe", "-r", "@", "-m", &tall]);
    let medium = format!("Medium\n{}End", "description line\n".repeat(9));
    run_jj_in(
        &fixture.path,
        &["describe", "-r", "subject(\"add hello\")", "-m", &medium],
    );
    let (view, cx) = open_repo(fixture.path.clone(), cx);
    cx.simulate_resize(size(px(1700.), px(1300.)));

    select(&view, cx, "Short");
    click(cx, "description-expansion");
    let bounds = |cx: &mut VisualTestContext, id: &'static str| cx.debug_bounds(id).unwrap();
    let date = bounds(cx, "detail-date");
    let commit = bounds(cx, "detail-full-commit-id");
    assert_eq!(
        date.left(),
        commit.left(),
        "the date and commit share a column"
    );
    assert!(cx.debug_bounds("detail-bookmark").is_some());
    let actions = bounds(cx, "detail-actions");
    assert_eq!(actions.bottom(), bounds(cx, "detail-card").bottom());
    assert!(actions.left() > commit.right());

    select(&view, cx, "Tall");
    click(cx, "description-expansion");
    let card = bounds(cx, "detail-card");
    let actions = bounds(cx, "detail-actions");
    assert!(actions.top() > card.bottom());
    assert_eq!(actions.right(), card.right());
    assert_eq!(actions.bottom(), bounds(cx, "description-body").bottom());

    select(&view, cx, "Medium");
    click(cx, "description-expansion");
    let card = bounds(cx, "detail-card");
    let body = bounds(cx, "description-body");
    assert_eq!(
        card.top(),
        body.top(),
        "text as tall as the card alone keeps it beside"
    );
    assert!(bounds(cx, "detail-actions").top() > card.bottom());
}
