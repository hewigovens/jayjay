use std::fs;

use gpui::{ClipboardItem, Entity, TestAppContext, VisualTestContext};
use jayjay_gpui::app::config;
use jayjay_gpui::repo::RepoWindow;
use jj_test::{LinearFixture, run_jj_in};

use crate::harness::{focus_view, open_fixture, select_file, settle_visual};

/// The find bar open over `find.rs`, which the working copy edits from `old` to `new`.
fn open_find_over<'a>(
    old: &str,
    new: &str,
    cx: &'a mut TestAppContext,
) -> (LinearFixture, Entity<RepoWindow>, &'a mut VisualTestContext) {
    let fixture = LinearFixture::build();
    fs::write(fixture.path.join("find.rs"), old).unwrap();
    run_jj_in(&fixture.path, &["commit", "-m", "baseline"]);
    fs::write(fixture.path.join("find.rs"), new).unwrap();
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_fixture(&fixture, cx);
    select_file(&view, "find.rs", cx);
    settle_visual(cx);
    focus_view(&view, cx);
    view.update(cx, |view, cx| view.open_find(cx));
    settle_visual(cx);
    (fixture, view, cx)
}

/// The current match's position and the number of matches.
fn position(view: &Entity<RepoWindow>, cx: &VisualTestContext) -> (usize, usize) {
    view.read_with(cx, |view, _| {
        (view.find_current_match(), view.find_match_count())
    })
}

#[gpui::test]
fn every_occurrence_is_a_stop_and_editing_the_query_stays_in_place(cx: &mut TestAppContext) {
    let (_fixture, view, cx) =
        open_find_over("", "charge(a); charge(b);\ncharge(c); charged();\n", cx);

    cx.simulate_input("charg");
    assert_eq!(position(&view, cx), (0, 4));
    cx.simulate_keystrokes("enter enter");
    assert_eq!(position(&view, cx), (2, 4));

    cx.simulate_input("e(");
    assert_eq!(position(&view, cx), (2, 3));
    cx.simulate_keystrokes("backspace");
    assert_eq!(position(&view, cx), (2, 4));

    cx.simulate_keystrokes("enter");
    cx.simulate_input("(");
    assert_eq!(
        position(&view, cx),
        (0, 3),
        "nothing after it matches, so it wraps"
    );
}

#[gpui::test]
fn a_query_without_matches_keeps_the_place_for_the_corrected_one(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_find_over("", "needle\nneedle\nneedle\n", cx);
    cx.simulate_input("needle");
    cx.simulate_keystrokes("enter enter");
    assert_eq!(position(&view, cx), (2, 3));

    cx.simulate_input("x");
    assert_eq!(position(&view, cx).1, 0);
    cx.simulate_keystrokes("backspace");
    assert_eq!(position(&view, cx), (2, 3));
}

#[gpui::test]
fn a_match_deep_in_a_wrapped_line_scrolls_to_its_own_row(cx: &mut TestAppContext) {
    let long = format!("{}needle(\n", "word ".repeat(20_000));
    let (_fixture, view, cx) = open_find_over("short\n", &long, cx);
    assert!(cx.debug_bounds("diff-content-row-0").is_some());

    cx.simulate_input("needle(");
    settle_visual(cx);
    assert_eq!(position(&view, cx), (0, 1));
    assert!(cx.debug_bounds("diff-content-row-0").is_none());
}

#[gpui::test]
fn a_match_deep_in_a_wrapped_side_scrolls_to_its_own_row(cx: &mut TestAppContext) {
    let long = format!("{}needle(\n", "word ".repeat(20_000));
    let (_fixture, view, cx) = open_find_over("short\n", &long, cx);
    cx.update(|_, cx| config::update(cx, |config| config.diff.side_by_side = true));
    settle_visual(cx);
    assert!(cx.debug_bounds("sbs-new-gutter-row-0").is_some());

    cx.simulate_input("needle(");
    settle_visual(cx);
    assert_eq!(position(&view, cx), (0, 1));
    assert!(cx.debug_bounds("sbs-new-gutter-row-0").is_none());
}

#[gpui::test]
fn pasted_lines_are_found_as_lines_and_enter_still_advances(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_find_over(
        "",
        "if a {\n    b();\n}\nif a {\n    b();\n}\nif a { b(); }\n",
        cx,
    );
    cx.write_to_clipboard(ClipboardItem::new_string("a {\r\n    b();".into()));
    cx.simulate_keystrokes("secondary-v");
    assert_eq!(position(&view, cx), (0, 2));

    cx.simulate_keystrokes("enter");
    assert_eq!(position(&view, cx), (1, 2));
    let query = view.read_with(cx, |view, _| view.find_query_text().map(str::to_owned));
    assert_eq!(query.as_deref(), Some("a {\n    b();"));
}
