use jayjay_primitives::{
    DiffEditDestination, DiffEditSpan, FileDiffStats, LineCount, LinePosition, LineSpan,
};

use crate::mock::{diff_edit_file, file_diff_stats, strings};

use super::*;

#[test]
fn line_hunk_and_file_toggles_only_move_changed_rows() {
    let mut session = DiffEditSession::default();
    session.load(diff_edit_file(
        "a",
        &[2, 3, 7].map(LinePosition::from_index),
    ));

    session.toggle_line("a", LinePosition::from_index(2));
    session.toggle_line("a", LinePosition::from_index(4));
    assert_eq!(
        session.selected_lines("a"),
        [2].map(LinePosition::from_index),
        "row 4 never changed"
    );
    assert!(
        session.is_selected("a", LinePosition::from_index(2))
            && !session.is_selected("a", LinePosition::from_index(3))
    );
    assert_eq!(session.checkbox("a"), DiffEditCheckbox::Some);

    session.select_lines("a", &[3, 4, 5].map(LinePosition::from_index));
    assert_eq!(
        session.selected_lines("a"),
        [2, 3].map(LinePosition::from_index)
    );

    session.toggle_file("a");
    assert_eq!(
        session.selected_lines("a"),
        [2, 3, 7].map(LinePosition::from_index)
    );
    assert_eq!(session.checkbox("a"), DiffEditCheckbox::All);
    assert_eq!(
        session.file_counts("a"),
        DiffEditFileCounts {
            selected: LineCount::new(3),
            changed: LineCount::new(3)
        }
    );

    session.toggle_file("a");
    assert!(session.selected_lines("a").is_empty());
    assert_eq!(session.checkbox("a"), DiffEditCheckbox::None);

    assert!(session.is_loaded("a"));
    session.unload();
    assert!(!session.is_loaded("a"));
}

#[test]
fn toggling_a_group_completes_then_clears_only_its_changed_rows() {
    let mut session = DiffEditSession::default();
    session.load(diff_edit_file(
        "a",
        &[2, 3, 7].map(LinePosition::from_index),
    ));
    session.toggle_line("a", LinePosition::from_index(7));
    session.toggle_line("a", LinePosition::from_index(2));

    let group = &[2, 3, 4].map(LinePosition::from_index);
    session.toggle_lines("a", group);
    assert_eq!(
        session.selected_lines("a"),
        [2, 3, 7].map(LinePosition::from_index)
    );
    session.toggle_lines("a", group);
    assert_eq!(
        session.selected_lines("a"),
        [7].map(LinePosition::from_index)
    );
    session.toggle_lines("a", group);
    assert_eq!(
        session.selected_lines("a"),
        [2, 3, 7].map(LinePosition::from_index)
    );
}

#[test]
fn reloading_a_file_keeps_only_the_rows_that_still_changed() {
    let mut session = DiffEditSession::default();
    session.load(diff_edit_file(
        "a",
        &[2, 3, 7].map(LinePosition::from_index),
    ));
    session.select_file("a");

    session.load(diff_edit_file("a", &[3, 9].map(LinePosition::from_index)));

    assert_eq!(
        session.selected_lines("a"),
        [3].map(LinePosition::from_index),
        "rows the reload dropped must not reach apply"
    );
}

#[test]
fn select_all_claims_files_as_they_load_until_deselected() {
    let mut session = DiffEditSession::default();
    session.load(diff_edit_file("a", &[1].map(LinePosition::from_index)));

    let pending = session.toggle_all(&strings(&["a", "b", "c"]));

    assert_eq!(pending, strings(&["b", "c"]));
    assert!(session.is_selecting_all());
    assert_eq!(
        session.selected_lines("a"),
        [1].map(LinePosition::from_index),
        "loaded files select now"
    );

    session.load(diff_edit_file("b", &[4, 5].map(LinePosition::from_index)));
    assert_eq!(
        session.selected_lines("b"),
        [4, 5].map(LinePosition::from_index)
    );
    assert!(
        !session.has_deselected_lines(),
        "a card still loading is not a deselection"
    );
    session.toggle_line("b", LinePosition::from_index(4));
    assert!(session.has_deselected_lines());
    session.toggle_line("b", LinePosition::from_index(4));
    session.skip("c");
    assert!(
        !session.is_selecting_all(),
        "an unsupported card must not hold Select All open"
    );

    assert!(session.should_deselect());
    assert!(session.toggle_all(&strings(&["a", "b"])).is_empty());
    assert!(!session.has_selection());
}

#[test]
fn summary_counts_only_files_with_selected_rows() {
    let mut session = DiffEditSession::default();
    session.load(diff_edit_file("a", &[2, 3].map(LinePosition::from_index)));
    session.load(diff_edit_file("b", &[5].map(LinePosition::from_index)));
    assert_eq!(
        session.summary_text(),
        "Select files, hunks, or lines, then choose where they go"
    );

    session.toggle_line("a", LinePosition::from_index(2));
    assert_eq!(
        session.summary(),
        DiffEditSelectionSummary {
            files: 1,
            lines: LineCount::ONE
        }
    );
    assert_eq!(session.summary_text(), "1 file, 1 line selected");

    session.select_file("b");
    session.toggle_line("a", LinePosition::from_index(3));
    assert_eq!(
        session.summary(),
        DiffEditSelectionSummary {
            files: 2,
            lines: LineCount::new(3)
        }
    );
    assert_eq!(session.summary_text(), "2 files, 3 lines selected");
}

#[test]
fn apply_builds_card_ordered_spans_and_inverts_for_remove_from_source() {
    let mut session = DiffEditSession::default();
    session.load(diff_edit_file(
        "a",
        &[2, 3, 4, 9].map(LinePosition::from_index),
    ));
    session.load(diff_edit_file("b", &[6].map(LinePosition::from_index)));
    session.select_lines("a", &[2, 3, 4].map(LinePosition::from_index));

    let ordered = strings(&["b", "a"]);
    let selections = session.selections(&ordered, DiffEditDestination::NewChild);
    assert_eq!(
        selections
            .iter()
            .map(|s| s.path.as_str())
            .collect::<Vec<_>>(),
        ["a"],
        "a file with nothing selected is left out"
    );
    assert_eq!(
        selections[0].line_spans,
        [DiffEditSpan {
            lines: LineSpan::through(LinePosition::from_index(2), LinePosition::from_index(4))
        }]
    );

    let inverse = session.selections(&ordered, DiffEditDestination::RemoveFromSource);
    assert_eq!(
        inverse.iter().map(|s| s.path.as_str()).collect::<Vec<_>>(),
        ["b", "a"],
        "keeping the unselected rows makes every loaded file a target"
    );
    assert_eq!(
        inverse[1].line_spans,
        [DiffEditSpan {
            lines: LineSpan::through(LinePosition::from_index(9), LinePosition::from_index(9))
        }]
    );
}

#[test]
fn discard_count_covers_unselected_rows_and_unopened_cards_but_not_skipped_ones() {
    let mut session = DiffEditSession::default();
    let cards = strings(&["a", "b", "bin"]);
    session.apply_stats(
        &cards,
        &[
            file_diff_stats("a", LineCount::new(4)),
            file_diff_stats("b", LineCount::new(5)),
            file_diff_stats("bin", LineCount::new(2)),
        ],
    );
    session.load(diff_edit_file(
        "a",
        &[2, 3, 4, 9].map(LinePosition::from_index),
    ));
    session.select_lines("a", &[2, 3].map(LinePosition::from_index));
    session.skip("bin");

    assert_eq!(
        session.discarded_lines(&cards),
        LineCount::new(2 + 5),
        "b is not loaded yet, so all of its rows go"
    );

    session.load(diff_edit_file(
        "b",
        &[1, 2, 3, 4, 5].map(LinePosition::from_index),
    ));
    session.select_file("b");
    assert_eq!(session.discarded_lines(&cards), LineCount::new(2));

    session.unload();
    assert_eq!(
        session.discarded_lines(&cards),
        LineCount::ZERO,
        "old-mode stats must not outlive a reset"
    );
}

#[test]
fn collapse_seeds_from_the_aggregate_then_the_per_file_pass_replaces_it() {
    let cards = strings(
        &(1..=40)
            .map(|ix| format!("f{ix}"))
            .collect::<Vec<_>>()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    let mut session = DiffEditSession::default();

    session.seed_collapse(&cards, None);
    assert!(
        session.is_collapsed("f1"),
        "stats-pending seed folds everything"
    );

    let stats: Vec<FileDiffStats> = cards
        .iter()
        .map(|path| file_diff_stats(path, LineCount::new(if path == "f1" { 400 } else { 1 })))
        .collect();
    session.apply_stats(&cards, &stats);
    assert!(
        session.is_collapsed("f1"),
        "the one large file stays folded"
    );
    assert!(!session.is_collapsed("f2"), "small files open again");
}

#[test]
fn reapplying_stats_keeps_manual_collapse_choices() {
    for (count, collapsed) in [(3, false), (31, true)] {
        let mut cards = strings(&["a"]);
        cards.extend((1..count).map(|ix| format!("f{ix}")));
        let mut stats = vec![FileDiffStats {
            deletions: LineCount::new(1000),
            ..file_diff_stats("a", LineCount::ONE)
        }];
        stats.extend(
            cards[1..]
                .iter()
                .map(|path| file_diff_stats(path, LineCount::ZERO)),
        );
        let mut session = DiffEditSession::default();

        session.apply_stats(&cards, &stats);
        assert!(
            cards
                .iter()
                .all(|path| session.is_collapsed(path) == collapsed)
        );

        session.toggle_collapse("f1");
        session.apply_stats(&cards, &stats);
        assert_eq!(session.is_collapsed("f1"), !collapsed);
        assert_eq!(session.is_collapsed("a"), collapsed);
    }
}

#[test]
fn setting_a_collapse_state_reports_whether_it_moved() {
    let mut session = DiffEditSession::default();

    assert!(session.set_collapsed("a", true));
    assert!(!session.set_collapsed("a", true));
    assert!(session.set_collapsed("a", false));

    session.collapse_all(&strings(&["a", "b"]));
    assert!(session.is_collapsed("a") && session.is_collapsed("b"));
    session.expand_all();
    assert!(!session.is_collapsed("a"));
}

#[test]
fn focus_enters_from_the_near_end_and_clamps_at_the_far_one() {
    let cards = strings(&["a", "b", "c"]);
    let mut session = DiffEditSession::default();

    assert_eq!(session.move_focus(&cards, true), Some("a"));
    assert_eq!(session.move_focus(&cards, true), Some("b"));
    assert_eq!(session.move_focus(&cards, false), Some("a"));
    assert_eq!(session.move_focus(&cards, false), Some("a"));

    session.set_focused("c");
    assert_eq!(session.move_focus(&cards, true), Some("c"));

    session.set_focused("gone");
    assert_eq!(
        session.move_focus(&cards, false),
        Some("c"),
        "a card that disappeared re-enters from the end"
    );

    session.prune_focus(&strings(&["a"]));
    assert_eq!(session.focused(), None);
}

#[test]
fn computing_a_card_reports_changed_rows_of_the_uncollapsed_diff() {
    let old: String = (1..=60).map(|line| format!("line {line}\n")).collect();
    let new = old.replace("line 30\n", "changed 30\n");

    let computed = DiffEditFileDiff::compute("sample.txt", &old, &new, false, false);

    assert_eq!(
        computed.changed_lines,
        [29, 30].map(LinePosition::from_index)
    );
    assert!(
        computed.collapsed_diff.lines.len() < 60,
        "the rendered diff is collapsed"
    );
    let changed_display: Vec<_> = computed
        .collapsed_to_full
        .iter()
        .filter(|mapping| computed.changed_lines.contains(&mapping.full_line))
        .map(|mapping| mapping.collapsed_line)
        .collect();
    assert_eq!(
        changed_display.len(),
        2,
        "every changed row stays reachable from a collapsed line"
    );
}
