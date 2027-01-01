use std::fs;

use crate::harness::{install_test_globals, load_selected_change_files, settle_visual};
use gpui::{
    Entity, Focusable, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext,
    TouchPhase, VisualTestContext, point, px, size,
};
use jayjay_core::diff::LineCount;
use jayjay_gpui::repo::RepoWindow;
use jj_test::{LinearFixture, run_jj_in};

/// Regression: the preview once grew to fit its full content instead of being clamped to the pane, leaving nothing to scroll.
#[gpui::test]
fn markdown_preview_scopes_to_changes_and_expands_collapsed_sections_in_place(
    cx: &mut TestAppContext,
) {
    install_test_globals(cx);
    let fixture = LinearFixture::build();
    let old_doc = "# Intro\n\nParagraph 1.\n\nParagraph 2.\n\nParagraph 3.\n\nOld ending.\n";
    let new_doc = "# Intro\n\nParagraph 1.\n\nParagraph 2.\n\nParagraph 3.\n\nNew ending.\n";
    fs::write(fixture.path.join("DOC.md"), old_doc).unwrap();
    run_jj_in(&fixture.path, &["commit", "-m", "add doc"]);
    fs::write(fixture.path.join("DOC.md"), new_doc).unwrap();
    run_jj_in(&fixture.path, &["describe", "-m", "edit ending"]);

    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    load_selected_change_files(&view, cx);
    settle_visual(cx);
    select_and_preview(&view, cx, "DOC.md");

    assert!(cx.debug_bounds("markdown-diff-removed").is_some());
    assert!(cx.debug_bounds("markdown-diff-added").is_some());
    let collapsed = cx
        .debug_bounds("markdown-diff-collapsed")
        .expect("unchanged sections should collapse");
    let before_height = cx
        .debug_bounds("markdown-document")
        .expect("markdown document")
        .size
        .height;

    cx.simulate_click(collapsed.center(), Modifiers::default());
    settle_visual(cx);
    let after_height = cx
        .debug_bounds("markdown-document")
        .expect("markdown document")
        .size
        .height;
    assert!(
        after_height > before_height,
        "clicking collapsed unchanged sections should expand them in place ({before_height:?} -> {after_height:?})"
    );
}

#[gpui::test]
fn scrolling_a_long_markdown_preview_moves_its_content(cx: &mut TestAppContext) {
    let (_fixture, view, cx) =
        open_repo_with_markdown_files(cx, &[("BIG.md", LineCount::new(400))]);
    select_and_preview(&view, cx, "BIG.md");

    let pane = cx
        .debug_bounds("markdown-preview-pane")
        .expect("preview pane");
    let before = view.read_with(cx, |view, _| view.markdown_preview_scroll_offset_y());
    assert_eq!(before, px(0.), "preview should open scrolled to the top");

    scroll_pane(cx, pane.center());

    let after = view.read_with(cx, |view, _| view.markdown_preview_scroll_offset_y());
    assert_eq!(
        after,
        px(-300.),
        "scrolling over the preview should move its content, not leave it stuck"
    );
}

#[gpui::test]
fn page_down_scrolls_the_markdown_preview_only_while_it_is_shown(cx: &mut TestAppContext) {
    let (_fixture, view, cx) =
        open_repo_with_markdown_files(cx, &[("BIG.md", LineCount::new(400))]);
    select_and_preview(&view, cx, "BIG.md");
    view.update_in(cx, |view, window, cx| {
        view.focus_handle(cx).focus(window, cx)
    });

    cx.simulate_keystrokes("pagedown");
    settle_visual(cx);
    let (preview, diff) = view.read_with(cx, |view, _| {
        (
            view.markdown_preview_scroll_offset_y(),
            view.diff_scroll_offset_y(),
        )
    });
    assert!(preview < px(0.), "Page Down should scroll the preview");
    assert_eq!(diff, px(0.), "the hidden text diff should not move");

    view.update_in(cx, |view, _, cx| view.toggle_markdown_rich_preview(cx));
    settle_visual(cx);
    cx.simulate_keystrokes("pagedown");
    settle_visual(cx);
    let diff = view.read_with(cx, |view, _| view.diff_scroll_offset_y());
    assert!(diff < px(0.), "Page Down should scroll the text diff again");
}

#[gpui::test]
fn switching_files_resets_the_markdown_preview_scroll(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo_with_markdown_files(
        cx,
        &[
            ("BIG.md", LineCount::new(400)),
            ("SMALL.md", LineCount::ONE),
        ],
    );
    select_and_preview(&view, cx, "BIG.md");

    let pane = cx
        .debug_bounds("markdown-preview-pane")
        .expect("preview pane");
    scroll_pane(cx, pane.center());
    let scrolled = view.read_with(cx, |view, _| view.markdown_preview_scroll_offset_y());
    assert_ne!(
        scrolled,
        px(0.),
        "scroll should have moved before switching files"
    );

    select_and_preview(&view, cx, "SMALL.md");

    let after_switch = view.read_with(cx, |view, _| view.markdown_preview_scroll_offset_y());
    assert_eq!(
        after_switch,
        px(0.),
        "selecting a different file should reset the preview scroll to the top"
    );
}

/// Regression: laid out as a flex row, the document once ignored the pane width and long paragraphs ran off the right edge.
#[gpui::test]
fn markdown_document_is_clamped_to_the_pane_width(cx: &mut TestAppContext) {
    let (_fixture, view, cx) =
        open_repo_with_markdown_files(cx, &[("WIDE.md", LineCount::new(40))]);
    select_and_preview(&view, cx, "WIDE.md");

    let pane = cx
        .debug_bounds("markdown-preview-pane")
        .expect("preview pane");
    let document = cx
        .debug_bounds("markdown-document")
        .expect("markdown document");
    assert!(
        document.size.width <= pane.size.width,
        "document width {:?} must not exceed pane width {:?}",
        document.size.width,
        pane.size.width
    );
}

fn scroll_pane(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-300.))),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    settle_visual(cx);
}

fn select_and_preview(view: &Entity<RepoWindow>, cx: &mut VisualTestContext, path: &str) {
    let ix = view.update_in(cx, |view, _, cx| {
        view.view_model()
            .read(cx)
            .files
            .as_ref()
            .unwrap()
            .iter()
            .position(|h| h.path == path)
            .unwrap_or_else(|| panic!("{path} present"))
    });
    view.update_in(cx, |view, _, cx| view.select_file(ix, cx));
    view.update_in(cx, |view, _, cx| view.toggle_markdown_rich_preview(cx));
    settle_visual(cx);
}

fn open_repo_with_markdown_files<'a>(
    cx: &'a mut TestAppContext,
    files: &[(&str, LineCount)],
) -> (LinearFixture, Entity<RepoWindow>, &'a mut VisualTestContext) {
    let fixture = LinearFixture::build();
    for (name, line_count) in files {
        let mut body = String::new();
        for i in 0..line_count.get() {
            let sentence = format!("Line number {i} of a long markdown document. ").repeat(8);
            body.push_str(&format!("{}\n\n", sentence.trim_end()));
        }
        fs::write(fixture.path.join(name), body).expect("write markdown fixture");
    }
    run_jj_in(&fixture.path, &["st"]);

    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    cx.simulate_resize(size(px(1200.), px(800.)));
    load_selected_change_files(&view, cx);
    settle_visual(cx);

    (fixture, view, cx)
}
