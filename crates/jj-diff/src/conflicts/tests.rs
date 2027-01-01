use super::*;
use crate::syntax::SyntaxToken;
use crate::types::{DiffLine, DiffSpan, DiffSpanStyle, LinePosition, LineSpan};

#[test]
fn annotates_conflict_lines_and_builds_first_class_blocks() {
    let mut lines = [
        line("line1", DiffSpanStyle::Context),
        line("<<<<<<< conflict 1 of 1", DiffSpanStyle::Added),
        line("%%%%%%% diff from: base", DiffSpanStyle::Added),
        line(
            "\\\\\\\\\\\\\\        to: destination",
            DiffSpanStyle::Added,
        ),
        line("-old", DiffSpanStyle::Added),
        line("+new", DiffSpanStyle::Added),
        line("+++++++ side", DiffSpanStyle::Added),
        line("side content", DiffSpanStyle::Added),
        line(">>>>>>> conflict 1 of 1 ends", DiffSpanStyle::Added),
        line("line3", DiffSpanStyle::Context),
    ];
    annotate_conflict_lines(&mut lines);

    assert_eq!(
        lines
            .iter()
            .map(|line| line.conflict_kind)
            .collect::<Vec<_>>(),
        vec![
            ConflictLineKind::None,
            ConflictLineKind::Start,
            ConflictLineKind::Section,
            ConflictLineKind::Section,
            ConflictLineKind::Removed,
            ConflictLineKind::Added,
            ConflictLineKind::Section,
            ConflictLineKind::Content,
            ConflictLineKind::End,
            ConflictLineKind::None,
        ]
    );

    let items = build_diff_display_items(&lines);

    assert_eq!(items.len(), 3);
    assert_eq!(
        items[0],
        DiffDisplayItem::Lines {
            span: LineSpan::through(LinePosition::START, LinePosition::START)
        }
    );
    let DiffDisplayItem::ConflictBlock { block } = &items[1] else {
        panic!("expected conflict block");
    };
    assert_eq!(block.lines, LineSpan::from_indexes(1..9));
    let labels = block
        .sections
        .iter()
        .map(|section| section.label.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        vec![
            "Conflict 1 of 1",
            "- Base",
            "+ Destination",
            "Side",
            "End Conflict 1 of 1"
        ]
    );
    assert_eq!(
        items[2],
        DiffDisplayItem::Lines {
            span: LineSpan::through(LinePosition::from_index(9), LinePosition::from_index(9))
        }
    );
}

#[test]
fn builds_clean_conflict_header_labels() {
    assert_eq!(
        conflict_display_text(ConflictLineKind::Start, "<<<<<<< conflict 1 of 2"),
        Some("Conflict 1 of 2".to_owned())
    );
    assert_eq!(
        conflict_display_text(ConflictLineKind::Section, "%%%%%%% diff from: base"),
        Some("- Base".to_owned())
    );
    assert_eq!(
        conflict_display_text(
            ConflictLineKind::Section,
            "%%%%%%% diff from: rytwxylk 82cae1de \"base\" (parents of rebased revision)"
        ),
        Some("- Common ancestor · rytwxylk \"base\"".to_owned())
    );
    assert_eq!(
        conflict_display_text(ConflictLineKind::Section, "\\\\\\\\\\\\\\ to: destination"),
        Some("+ Destination".to_owned())
    );
    assert_eq!(
        conflict_display_text(
            ConflictLineKind::Section,
            "\\\\\\\\\\\\\\ to: qwuknwyk e862f4b9 \"main: conflicting edits\" (rebase destination)"
        ),
        Some("+ Rebase destination · qwuknwyk \"main: conflicting edits\"".to_owned())
    );
    assert_eq!(
        conflict_display_text(
            ConflictLineKind::Section,
            "+++++++ npoqsuqs 54aee1ed \"feature: conflicting edits\" (rebased revision)"
        ),
        Some("Change being rebased · npoqsuqs \"feature: conflicting edits\"".to_owned())
    );
    assert_eq!(
        conflict_display_text(ConflictLineKind::End, ">>>>>>> conflict 1 of 2 ends"),
        Some("End Conflict 1 of 2".to_owned())
    );
    assert_eq!(
        conflict_display_text(ConflictLineKind::Content, "plain"),
        None
    );
    assert_eq!(
        conflict_display_text(ConflictLineKind::Start, "Conflict 1 of 2"),
        None
    );
}

#[test]
fn unlabeled_markers_fall_back_to_generic_section_labels() {
    let mut lines = [
        line("<<<<<<<", DiffSpanStyle::Added),
        line("%%%%%%%", DiffSpanStyle::Added),
        line("-base", DiffSpanStyle::Added),
        line("+++++++", DiffSpanStyle::Added),
        line("side", DiffSpanStyle::Added),
        line(">>>>>>>", DiffSpanStyle::Added),
    ];
    annotate_conflict_lines(&mut lines);

    let items = build_diff_display_items(&lines);
    let DiffDisplayItem::ConflictBlock { block } = &items[0] else {
        panic!("expected conflict block");
    };
    assert_eq!(
        block
            .sections
            .iter()
            .map(|section| section.label.as_str())
            .collect::<Vec<_>>(),
        vec![
            "Conflict",
            "Conflict section",
            "Conflict section",
            "Conflict ends"
        ]
    );
}

#[test]
fn names_each_side_on_its_own_row_and_leaves_code_untouched() {
    let mut lines = [
        line("line1", DiffSpanStyle::Context),
        line("<<<<<<< conflict 1 of 2", DiffSpanStyle::Added),
        line(
            "%%%%%%% diff from: rytwxylk 82cae1de \"base\" (parents of rebased revision)",
            DiffSpanStyle::Added,
        ),
        line("-value = base", DiffSpanStyle::Removed),
        line(
            "\\\\\\\\\\\\\\ to: qwuknwyk e862f4b9 \"main: conflicting edits\" (rebase destination)",
            DiffSpanStyle::Added,
        ),
        line("+value = main", DiffSpanStyle::Added),
        line(
            "+++++++ npoqsuqs 54aee1ed \"feature: conflicting edits\" (rebased revision)",
            DiffSpanStyle::Added,
        ),
        line("value = feature", DiffSpanStyle::Added),
        line(">>>>>>> conflict 1 of 2 ends", DiffSpanStyle::Added),
        line("line3", DiffSpanStyle::Context),
    ];
    annotate_conflict_lines(&mut lines);

    let display = build_diff_display_lines(&lines);
    let texts = display.iter().map(DiffLine::text).collect::<Vec<_>>();

    assert_eq!(
        texts,
        vec![
            "line1",
            "Conflict 1 of 2",
            "- Common ancestor · rytwxylk \"base\"",
            "-value = base",
            "+ Rebase destination · qwuknwyk \"main: conflicting edits\"",
            "+value = main",
            "Change being rebased · npoqsuqs \"feature: conflicting edits\"",
            "value = feature",
            "line3"
        ]
    );
    assert_eq!(display[1].conflict_kind, ConflictLineKind::Start);
    assert_eq!(display[1].old_line_position, None);
    assert_eq!(display[1].new_line_position, None);
}

#[test]
fn diff_target_is_named_by_its_role() {
    assert_eq!(
        conflict_display_text(
            ConflictLineKind::Section,
            "\\\\\\\\\\\\\\ to: npoqsuqs 54aee1ed \"feature\" (rebased revision)"
        ),
        Some("+ Change being rebased · npoqsuqs \"feature\"".to_owned())
    );
}

#[test]
fn caps_a_long_change_title() {
    let label = conflict_display_text(
        ConflictLineKind::Section,
        "+++++++ qwuknwyk e862f4b9 \"this is a very long change title that says \"hi\" and wraps the row\" (rebase destination)",
    );
    assert_eq!(
        label.as_deref(),
        Some("Rebase destination · qwuknwyk \"this is a very long change title that sa…\"")
    );
}

#[test]
fn a_resolved_conflict_is_a_plain_diff() {
    let mut lines = [
        line("<<<<<<< conflict 1 of 1", DiffSpanStyle::Removed),
        line("%%%%%%% diff from: base", DiffSpanStyle::Removed),
        line("-old", DiffSpanStyle::Removed),
        line("+++++++ side", DiffSpanStyle::Removed),
        line("side content", DiffSpanStyle::Context),
        line(">>>>>>> conflict 1 of 1 ends", DiffSpanStyle::Removed),
    ];
    annotate_conflict_lines(&mut lines);

    assert!(
        lines
            .iter()
            .all(|line| line.conflict_kind == ConflictLineKind::None)
    );
}

#[test]
fn removed_markers_neither_open_nor_close_the_remaining_conflict() {
    let mut lines = [
        line("<<<<<<< conflict 1 of 2", DiffSpanStyle::Removed),
        line("resolved", DiffSpanStyle::Context),
        line(">>>>>>> conflict 1 of 2 ends", DiffSpanStyle::Removed),
        line("<<<<<<< conflict 2 of 2", DiffSpanStyle::Removed),
        line("<<<<<<< conflict 1 of 1", DiffSpanStyle::Added),
        line("+++++++ side", DiffSpanStyle::Context),
        line("unresolved", DiffSpanStyle::Context),
        line(">>>>>>> conflict 2 of 2 ends", DiffSpanStyle::Removed),
        line(">>>>>>> conflict 1 of 1 ends", DiffSpanStyle::Added),
        line("tail", DiffSpanStyle::Context),
    ];
    annotate_conflict_lines(&mut lines);

    assert_eq!(
        lines.map(|line| line.conflict_kind),
        [
            ConflictLineKind::None,
            ConflictLineKind::None,
            ConflictLineKind::None,
            ConflictLineKind::None,
            ConflictLineKind::Start,
            ConflictLineKind::Section,
            ConflictLineKind::Content,
            ConflictLineKind::Content,
            ConflictLineKind::End,
            ConflictLineKind::None,
        ]
    );
}

fn line(text: &str, style: DiffSpanStyle) -> DiffLine {
    DiffLine {
        old_line_position: None,
        new_line_position: Some(LinePosition::START),
        style,
        spans: vec![DiffSpan {
            text: text.to_owned(),
            style,
            token: SyntaxToken::Plain,
            tooltip: None,
        }],
        conflict_kind: ConflictLineKind::None,
        no_eof_newline: false,
        context_region: None,
        moved: None,
        reflowed: false,
    }
}
