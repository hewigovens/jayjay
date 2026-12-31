use super::*;

#[test]
fn line_styles_and_numbers_for_add_remove_modify_and_empty_sides() {
    use DiffSpanStyle::{Added, Context, Removed};
    let cases = [
        ("hello\nworld\n", "hello\nworld\n", vec![Context, Context]),
        ("a\nc\n", "a\nb\nc\n", vec![Context, Added, Context]),
        ("a\nb\nc\n", "a\nc\n", vec![Context, Removed, Context]),
        (
            "a\nold\nc\n",
            "a\nnew\nc\n",
            vec![Context, Removed, Added, Context],
        ),
        ("", "hello\nworld\n", vec![Added, Added]),
        ("hello\nworld\n", "", vec![Removed, Removed]),
        (
            "a\nb\nc\nd\ne\nf\ng\n",
            "a\nb\nX\nd\ne\nf\ng\n",
            vec![
                Context, Context, Removed, Added, Context, Context, Context, Context,
            ],
        ),
    ];
    for (old, new, styles) in cases {
        let diff = compute_file_diff_full("test.txt", old, new, false);
        assert_eq!(
            diff.lines.iter().map(|l| l.style).collect::<Vec<_>>(),
            styles,
            "{old:?} -> {new:?}"
        );
        let mut old_lines = LinePosition::all();
        let mut new_lines = LinePosition::all();
        for line in &diff.lines {
            let old_line = if line.style == Added {
                None
            } else {
                old_lines.next()
            };
            let new_line = if line.style == Removed {
                None
            } else {
                new_lines.next()
            };
            assert_eq!(
                (line.old_line_position, line.new_line_position),
                (old_line, new_line),
                "{old:?} -> {new:?}"
            );
        }
    }
}

#[test]
fn histogram_diff_keeps_repeated_dependency_lines_as_context() {
    let old = r#"tree-sitter = "0.26"
tree-sitter-highlight = "0.26"
tree-sitter-rust = "0.24"
tree-sitter-typescript = "0.23"
tree-sitter-python = "0.23"
tree-sitter-json = "0.24"
tree-sitter-toml = "0.20"
tree-sitter-html = "0.23"
tree-sitter-go = "0.23"
tree-sitter-cpp = "0.23"
"#;
    let new = r#"tree-sitter = "0.26"
tree-sitter-highlight = "0.26"
tree-sitter-rust = "0.24"
tree-sitter-javascript = "0.25"
tree-sitter-typescript = "0.23"
tree-sitter-python = "0.23"
tree-sitter-json = "0.24"
tree-sitter-toml = "0.20"
tree-sitter-css = "0.23"
tree-sitter-html = "0.23"
tree-sitter-go = "0.23"
tree-sitter-c = "0.23"
tree-sitter-cpp = "0.23"
"#;
    let diff = compute_file_diff("Cargo.toml", old, new, false);
    let changed: Vec<_> = diff
        .lines
        .iter()
        .filter(|l| l.is_changed())
        .map(|l| (l.style, l.text()))
        .collect();
    assert_eq!(
        changed,
        [
            "tree-sitter-javascript = \"0.25\"",
            "tree-sitter-css = \"0.23\"",
            "tree-sitter-c = \"0.23\""
        ]
        .map(|text| (DiffSpanStyle::Added, text.to_owned()))
    );
}

#[test]
fn histogram_diff_handles_scattered_line_and_word_edits_on_a_small_stack() {
    std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| {
            let edits = 1500;
            for separator in ["\n", " "] {
                let old: String = (0..edits)
                    .map(|i| format!("anchor{i}{separator}oldvalue{i}{separator}"))
                    .collect();
                let new: String = (0..edits)
                    .map(|i| format!("anchor{i}{separator}newvalue{i}{separator}"))
                    .collect();
                let diff = compute_file_diff_full("test.txt", &old, &new, false);
                for (style, expected) in [
                    (DiffSpanStyle::Removed, "old"),
                    (DiffSpanStyle::Added, "new"),
                ] {
                    let changed: String = diff
                        .lines
                        .iter()
                        .flat_map(|line| &line.spans)
                        .filter(|span| span.style == style)
                        .map(|span| span.text.as_str())
                        .collect();
                    assert_eq!(changed, expected.repeat(edits), "{separator:?}");
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn change_groups_are_contiguous_runs_of_changed_lines() {
    let diff = compute_file_diff("test.txt", "a\nold\nc\nold2\n", "a\nnew\nc\nnew2\n", false);

    let groups = change_groups(&diff.lines);

    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].index, 0);
    assert_eq!(groups[0].lines.start(), LinePosition::from_index(1));
    assert_eq!(groups[0].anchor_side, DiffSide::Old);
    assert_eq!(groups[0].anchor_line, LinePosition::from_index(1));
    assert_eq!(groups[0].anchor_excerpt, "old");
    assert_eq!(groups[1].index, 1);
    assert_eq!(groups[1].lines.start(), LinePosition::from_index(4));
}

#[test]
fn change_group_for_anchor_requires_matching_side_line_and_excerpt() {
    let diff = compute_file_diff("test.txt", "a\nold\nc\n", "a\nnew\nc\n", false);

    let group = change_group_for_anchor(
        &diff.lines,
        DiffSide::New,
        LinePosition::from_index(1),
        "new",
    )
    .expect("new-side anchor maps");
    assert_eq!(group.index, 0);
    assert!(
        change_group_for_anchor(
            &diff.lines,
            DiffSide::New,
            LinePosition::from_index(1),
            "other"
        )
        .is_none()
    );
    assert!(
        change_group_for_anchor(
            &diff.lines,
            DiffSide::Old,
            LinePosition::from_index(1),
            "new"
        )
        .is_none()
    );
}

#[test]
fn whitespace_is_trimmed_from_text_and_optionally_ignored_in_pairing() {
    let diff = compute_file_diff(
        "test.txt",
        "hello   \nworld  \n",
        "hello   \nchanged  \n",
        false,
    );
    assert_eq!(diff.lines[0].text(), "hello");

    let diff = compute_file_diff("test.txt", "a  b\n", "a b\n", false);
    assert!(diff.lines.iter().any(DiffLine::is_changed));
    assert!(!diff.whitespace_only_hidden);

    let diff = compute_file_diff("test.txt", "a  b\n", "a b\n", true);
    assert!(diff.lines.iter().all(|l| !l.is_changed()));
    assert!(diff.whitespace_only_hidden);
}

#[test]
fn unified_replacements_group_sides_without_changing_pairs_or_anchors() {
    let diff = compute_file_diff_full(
        "sample.rs",
        "head\nlet a = 1;\nlet b = 2;\nmiddle\nold one\nold two\nold three\ntail\n",
        "head\nlet a = 10;\nlet b = 20;\nlet c = 30;\nmiddle\nnew one\ntail\n",
        false,
    );
    let display = build_diff_display_lines(&diff.lines);
    assert_eq!(
        display.iter().map(DiffLine::text).collect::<Vec<_>>(),
        [
            "head",
            "let a = 1;",
            "let b = 2;",
            "let a = 10;",
            "let b = 20;",
            "let c = 30;",
            "middle",
            "old one",
            "old two",
            "old three",
            "new one",
            "tail"
        ],
    );
    for line in &display {
        let original = diff
            .lines
            .iter()
            .find(|original| {
                original.old_line_position == line.old_line_position
                    && original.new_line_position == line.new_line_position
            })
            .unwrap();
        assert_eq!(span_info(line), span_info(original));
        if let Some((side, line_position)) = line.anchor_side_and_position() {
            let before =
                change_group_for_anchor(&diff.lines, side, line_position, &line.text()).unwrap();
            let after =
                change_group_for_anchor(&display, side, line_position, &line.text()).unwrap();
            assert_eq!((before.index, before.lines), (after.index, after.lines));
        }
    }
    assert_eq!(
        sbs_line_to_row(&diff.lines),
        [0, 1, 2, 1, 2, 3, 4, 5, 6, 7, 5, 8].map(LinePosition::from_index)
    );
    let rows = build_side_by_side_rows(&diff.lines);
    assert_eq!(
        rows.iter()
            .map(|row| (row.old.text(), row.new.text()))
            .collect::<Vec<_>>(),
        [
            ("head", "head"),
            ("let a = 1;", "let a = 10;"),
            ("let b = 2;", "let b = 20;"),
            ("", "let c = 30;"),
            ("middle", "middle"),
            ("old one", "new one"),
            ("old two", ""),
            ("old three", ""),
            ("tail", "tail")
        ]
        .map(|(old, new)| (old.to_owned(), new.to_owned())),
    );
}

#[test]
fn invisible_line_changes_render_as_distinct_rows() {
    let diff = compute_file_diff("t.txt", "a\r\nb\r\n", "a\nb\n", false);
    assert_eq!(diff.lines.iter().filter(|l| l.is_changed()).count(), 4);
    assert_eq!(
        count_changed_lines("a\r\nb\r\n", "a\nb\n", false),
        (LineCount::new(2), LineCount::new(2))
    );
    let diff = compute_file_diff("t.txt", "a\r\nb\r\n", "a\nb\n", true);
    assert!(diff.lines.iter().all(|l| !l.is_changed()));
    assert!(diff.whitespace_only_hidden);

    let diff = compute_file_diff("t.txt", "foo \n", "foo\n", false);
    let removed = diff
        .lines
        .iter()
        .find(|l| l.style == DiffSpanStyle::Removed)
        .expect("removed row");
    assert_eq!(removed.text(), "foo ");
    assert!(
        removed
            .spans
            .iter()
            .any(|span| span.style == DiffSpanStyle::Removed && span.text == " "),
        "the dropped trailing space is marked: {:?}",
        removed.spans
    );
}
