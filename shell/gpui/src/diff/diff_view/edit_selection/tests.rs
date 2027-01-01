use jayjay_core::diff::{
    DiffSpanStyle, LinePosition, LineSpan, compute_file_diff, compute_file_diff_full,
};

use super::*;

#[test]
fn empty_selection_yields_no_spans() {
    let old = "a\nb\n";
    let new = "a\nx\n";
    let collapsed = compute_file_diff("f.txt", old, new, false);
    let spans = display_span_to_diff_edit_spans(
        "f.txt",
        &collapsed.lines,
        old,
        new,
        false,
        LineSpan::through(LinePosition::START, LinePosition::START),
    );
    assert!(spans.is_empty());
}

#[test]
fn contiguous_added_and_removed_pair_collapses_to_one_span() {
    let old = "a\nb\nc\n";
    let new = "a\nx\nc\n";
    let collapsed = compute_file_diff("f.txt", old, new, false);
    let (removed, _) = LinePosition::all()
        .zip(&collapsed.lines)
        .find(|(_, line)| line.style == DiffSpanStyle::Removed)
        .expect("removed line present");
    let (added, _) = LinePosition::all()
        .zip(&collapsed.lines)
        .find(|(_, line)| line.style == DiffSpanStyle::Added)
        .expect("added line present");

    let spans = display_span_to_diff_edit_spans(
        "f.txt",
        &collapsed.lines,
        old,
        new,
        false,
        LineSpan::through(removed, added),
    );
    assert_eq!(spans.len(), 1);
    let full = compute_file_diff_full("f.txt", old, new, false);
    let (expected_removed, _) = LinePosition::all()
        .zip(&full.lines)
        .find(|(_, line)| line.style == DiffSpanStyle::Removed)
        .unwrap();
    let (expected_added, _) = LinePosition::all()
        .zip(&full.lines)
        .find(|(_, line)| line.style == DiffSpanStyle::Added)
        .unwrap();
    assert_eq!(
        spans[0].lines,
        LineSpan::through(expected_removed, expected_added)
    );
}

#[test]
fn maps_collapsed_display_index_to_full_diff_line_when_context_is_hidden() {
    let mut old_lines: Vec<String> = (1..=30).map(|n| format!("line{n}")).collect();
    old_lines[4] = "old5".to_owned();
    old_lines[24] = "old25".to_owned();
    let mut new_lines = old_lines.clone();
    new_lines[4] = "new5".to_owned();
    new_lines[24] = "new25".to_owned();
    let old = old_lines.join("\n") + "\n";
    let new = new_lines.join("\n") + "\n";

    let collapsed = compute_file_diff("f.txt", &old, &new, false);
    assert!(
        collapsed
            .lines
            .iter()
            .any(|l| l.style == DiffSpanStyle::Separator),
        "the gap between the two edits must collapse for this test to be meaningful"
    );

    let (display_line, _) = LinePosition::all()
        .zip(&collapsed.lines)
        .find(|(_, line)| {
            line.style == DiffSpanStyle::Added
                && line.new_line_position == LinePosition::from_number(25)
        })
        .expect("second edit's added line is displayed");

    let full = compute_file_diff_full("f.txt", &old, &new, false);
    let (expected_full_line, _) = LinePosition::all()
        .zip(&full.lines)
        .find(|(_, line)| {
            line.style == DiffSpanStyle::Added
                && line.new_line_position == LinePosition::from_number(25)
        })
        .unwrap();
    assert_ne!(
        display_line, expected_full_line,
        "display index must diverge from the full-diff line for this regression test to mean anything"
    );

    let spans = display_span_to_diff_edit_spans(
        "f.txt",
        &collapsed.lines,
        &old,
        &new,
        false,
        LineSpan::through(display_line, display_line),
    );
    assert_eq!(
        spans[0].lines,
        LineSpan::through(expected_full_line, expected_full_line)
    );
}

#[test]
fn two_selected_pairs_far_apart_yield_two_spans() {
    let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\n";
    let new = "a\nx\nc\nd\ne\nf\ng\nh\ni\ny\nk\n";
    let collapsed = compute_file_diff("f.txt", old, new, false);

    let spans = display_span_to_diff_edit_spans(
        "f.txt",
        &collapsed.lines,
        old,
        new,
        false,
        LineSpan::from_indexes(0..collapsed.lines.len()),
    );
    assert_eq!(spans.len(), 2, "the two edits are not adjacent");
}

#[test]
fn selection_covers_whole_change_group_requires_more_than_one_changed_line() {
    let old = "a\nb\nc\n";
    let new = "a\nx\nc\n";
    let collapsed = compute_file_diff("f.txt", old, new, false);
    let (removed, _) = LinePosition::all()
        .zip(&collapsed.lines)
        .find(|(_, line)| line.style == DiffSpanStyle::Removed)
        .unwrap();
    assert!(!selection_covers_whole_change_group(
        &collapsed.lines,
        LineSpan::through(removed, removed)
    ));
}

#[test]
fn selection_covers_whole_change_group_true_for_exact_group_bounds() {
    let old = "a\nb\nc\ne\n";
    let new = "a\nx\ny\ne\n";
    let collapsed = compute_file_diff("f.txt", old, new, false);
    let (first, _) = LinePosition::all()
        .zip(&collapsed.lines)
        .find(|(_, line)| line.is_changed())
        .unwrap();
    let (last, _) = LinePosition::all()
        .zip(&collapsed.lines)
        .filter(|(_, line)| line.is_changed())
        .last()
        .unwrap();
    assert!(selection_covers_whole_change_group(
        &collapsed.lines,
        LineSpan::through(first, last)
    ));
    assert!(!selection_covers_whole_change_group(
        &collapsed.lines,
        LineSpan::through(LinePosition::START, last)
    ));
}
