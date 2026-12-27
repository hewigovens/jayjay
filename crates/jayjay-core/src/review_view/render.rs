use std::collections::HashMap;

use jj_diff::{DiffSide, DiffSpan, DiffSpanStyle, MovedRow, RowSide};
use serde_json::{Value, json};

/// Presentation data only; diffing, syntax, and row pairing belong to jj-diff.
pub fn diff(
    path: &str,
    before: &str,
    after: &str,
    ignore_whitespace: bool,
    show_all: bool,
    split: bool,
    syntax_aware: bool,
) -> Value {
    let compute = match (show_all, syntax_aware) {
        (false, false) => jj_diff::compute_file_diff,
        (false, true) => jj_diff::compute_file_diff_syntax,
        (true, false) => jj_diff::compute_file_diff_full,
        (true, true) => jj_diff::compute_file_diff_full_syntax,
    };
    let mut diff = compute(path, before, after, ignore_whitespace);
    // jj-diff keeps the head and tail of an unchanged file as context; the page shows its empty state instead.
    if !show_all && !diff.lines.iter().any(jj_diff::DiffLine::is_changed) {
        diff.lines.clear();
    }
    diff.detect_moves(before, after);
    let display = jj_diff::build_diff_display_lines(&diff.lines);
    let groups = jj_diff::change_groups(&display);
    let mut group_by_line = HashMap::new();
    for group in &groups {
        for line in &display[group.start_line as usize - 1..group.end_line as usize] {
            if let Some(anchor) = jj_diff::anchor_side_and_number(line) {
                group_by_line.insert(anchor, group.index);
            }
        }
    }
    let (added, removed) = jj_diff::count_changed_lines(before, after, ignore_whitespace);
    let eof = |line_no: fn(&jj_diff::DiffLine) -> Option<u32>| {
        diff.lines
            .iter()
            .filter(|line| line.no_eof_newline)
            .find_map(line_no)
            .map(|n| n.to_string())
    };
    let old_eof = eof(|line| line.old_line_no);
    let new_eof = eof(|line| line.new_line_no);
    let rows: Vec<Value> = if split {
        jj_diff::build_side_by_side_rows(&diff.lines)
            .iter()
            .map(|row| {
                json!({
                    "cells": [side(&row.old, old_eof.as_deref(), &group_by_line), side(&row.new, new_eof.as_deref(), &group_by_line)],
                    "fullWidth": row.full_width,
                })
            })
            .collect()
    } else {
        display.iter()
            .map(|line| {
                json!({"cells": [{
                    "oldLine": line.old_line_no,
                    "newLine": line.new_line_no,
                    "style": style(line.style),
                    "spans": spans(&line.spans),
                    "noEofNewline": line.no_eof_newline,
                    "moved": moved(line.moved),
                    "reflowed": line.reflowed,
                    "anchor": jj_diff::anchor_side_and_number(line).map(|(side, number)| anchor(side, number, &group_by_line)),
                }], "fullWidth": false})
            })
            .collect()
    };
    json!({
        "language": diff.language,
        "added": added,
        "removed": removed,
        "whitespaceOnlyHidden": diff.whitespace_only_hidden,
        "rows": rows,
    })
}

fn side(side: &RowSide, eof_line: Option<&str>, groups: &HashMap<(DiffSide, u32), u32>) -> Value {
    // Full-width conflict rows put removed lines in the new cell, so the anchor side follows the line's style, not its cell.
    let source = match side.style {
        DiffSpanStyle::Removed => Some(DiffSide::Old),
        DiffSpanStyle::Added => Some(DiffSide::New),
        _ => None,
    };
    json!({
        "oldLine": side.line_no,
        "newLine": null,
        "style": style(side.style),
        "spans": spans(&side.spans),
        "noEofNewline": eof_line == Some(side.line_no.as_str()),
        "moved": moved(side.moved),
        "reflowed": side.reflowed,
        "anchor": source.zip(side.line_no.parse::<u32>().ok()).map(|(source, number)| anchor(source, number, groups)),
    })
}

fn moved(moved: Option<MovedRow>) -> Option<Value> {
    moved.map(|row| {
        json!({
            "counterpartLine": row.counterpart_line,
            "startsBlock": row.starts_block,
        })
    })
}

fn anchor(side: DiffSide, line: u32, groups: &HashMap<(DiffSide, u32), u32>) -> Value {
    json!({ "side": if side == DiffSide::Old { "old" } else { "new" }, "line": line, "group": groups.get(&(side, line)) })
}

fn spans(spans: &[DiffSpan]) -> Vec<Value> {
    spans
        .iter()
        .map(|span| {
            json!({
                "text": span.text,
                "style": style(span.style),
                "token": format!("{:?}", span.token),
                "tooltip": span.tooltip,
            })
        })
        .collect()
}

fn style(style: DiffSpanStyle) -> &'static str {
    match style {
        DiffSpanStyle::Context => "context",
        DiffSpanStyle::Added => "added",
        DiffSpanStyle::Removed => "removed",
        DiffSpanStyle::Unchanged => "unchanged",
        DiffSpanStyle::Separator => "separator",
    }
}

#[cfg(test)]
mod tests {
    use super::diff;

    #[test]
    fn split_padding_and_eof_survive_the_browser_boundary() {
        let view = diff("a.txt", "old\n", "new\nextra", false, true, true, false);
        let rows = view["rows"].as_array().unwrap();
        assert_eq!(view["added"], 2);
        assert_eq!(view["removed"], 1);
        assert_eq!(rows[1]["cells"][0]["oldLine"], "");
        assert_eq!(rows[1]["cells"][1]["noEofNewline"], true);
    }

    #[test]
    fn an_unchanged_file_has_rows_only_when_every_line_is_asked_for() {
        let text = (1..=20).map(|n| format!("line {n}\n")).collect::<String>();
        let rows =
            |show_all| diff("a.txt", &text, &text, false, show_all, false, false)["rows"].clone();
        assert_eq!(rows(false).as_array().unwrap().len(), 0);
        assert_eq!(rows(true).as_array().unwrap().len(), 20);
    }

    #[test]
    fn deleted_conflict_lines_anchor_to_the_old_side_in_split_view() {
        let conflict = "<<<<<<< conflict 1 of 1\n%%%%%%% diff from base to side #1\n-a\n+b\n+++++++ side #2\nc\n>>>>>>> conflict 1 of 1 ends\n";
        let after = conflict.replace("c\n>", ">");
        assert_ne!(after, conflict);
        let view = diff("a.txt", conflict, &after, false, true, true, false);
        let anchors: Vec<_> = view["rows"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|row| {
                row["cells"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|cell| cell["anchor"].clone())
            })
            .filter(|anchor| !anchor.is_null())
            .collect();
        assert!(
            view["rows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["fullWidth"] == true)
        );
        assert!(!anchors.is_empty());
        assert!(
            anchors
                .iter()
                .all(|anchor| anchor["side"] == "old" && !anchor["group"].is_null())
        );
    }

    #[test]
    fn moved_blocks_survive_the_browser_boundary_in_unified_and_split_views() {
        let block = "fn helper(x: i32) -> i32 {\n    let doubled = x * 2;\n    doubled + 1\n}\n";
        let filler = (0..6)
            .map(|i| format!("fn keep_{i}() -> i32 {{ {i} }}\n"))
            .collect::<String>();
        let before = format!("{block}\n{filler}");
        let after = format!("{filler}\n{block}");
        for split in [false, true] {
            let view = diff("moved.rs", &before, &after, false, false, split, false);
            let moved_starts: Vec<_> = view["rows"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|row| row["cells"].as_array().unwrap())
                .filter(|cell| cell["moved"]["startsBlock"] == true)
                .map(|cell| {
                    (
                        cell["style"].as_str().unwrap().to_owned(),
                        cell["moved"]["counterpartLine"].as_u64().unwrap(),
                    )
                })
                .collect();
            assert_eq!(moved_starts.len(), 2, "split={split}: {moved_starts:?}");
            assert!(moved_starts.iter().any(|(style, _)| style == "removed"));
            assert!(moved_starts.iter().any(|(style, _)| style == "added"));
        }
    }

    #[test]
    fn only_syntax_aware_diffs_mark_reflowed_rows() {
        let before = "fn f() {\n    if ready {\n        launch(state, window);\n        refresh(state);\n    }\n}\n";
        let after = "fn f() {\n    launch(state, window);\n    refresh(state);\n}\n";
        for (show_all, split) in [(false, false), (false, true), (true, false), (true, true)] {
            let reflowed = |syntax_aware| {
                diff("a.rs", before, after, false, show_all, split, syntax_aware)["rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|row| row["cells"].as_array().unwrap())
                    .filter(|cell| cell["reflowed"] == true)
                    .count()
            };
            assert_eq!(reflowed(false), 0);
            assert_eq!(reflowed(true), 4, "show_all={show_all} split={split}");
        }
    }
}
