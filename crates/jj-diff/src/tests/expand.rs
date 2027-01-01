use std::collections::HashSet;

use super::fixtures::{regions, three_gap_diff};
use super::*;

#[test]
fn show_more_reveals_suffix_below_stable_separator_repeatedly() {
    let (diff, old, new) = three_gap_diff();
    let middle = regions(&diff)[1];
    assert!(middle.line_count > LineCount::new(20));
    let mut expandable = ExpandableDiff::new(diff, old, new);

    let first = expandable
        .expand(
            middle.id,
            ContextExpansion::ShowMore {
                line_count: LineCount::new(10),
            },
        )
        .unwrap();
    let separator_index = first
        .diff
        .lines
        .iter()
        .position(|line| {
            line.context_region
                .is_some_and(|region| region.id == middle.id)
        })
        .unwrap();
    let remaining = first.diff.lines[separator_index].context_region.unwrap();
    assert_eq!(remaining.id, middle.id);
    assert_eq!(
        Some(remaining.line_count),
        middle.line_count.checked_sub(LineCount::new(10))
    );
    assert_eq!(
        first.inserted.start(),
        LinePosition::from_index(separator_index as u32 + 1)
    );
    assert_eq!(first.inserted.count(), LineCount::new(10));
    assert_eq!(
        first.diff.lines[separator_index + 1].new_line_position,
        middle.new_start_line.checked_add(remaining.line_count)
    );

    let second = expandable
        .expand(
            middle.id,
            ContextExpansion::ShowMore {
                line_count: LineCount::new(10),
            },
        )
        .unwrap();
    let remaining = second
        .diff
        .lines
        .iter()
        .find_map(|line| line.context_region.filter(|region| region.id == middle.id))
        .unwrap();
    assert_eq!(remaining.id, middle.id);
    assert_eq!(
        Some(remaining.line_count),
        middle.line_count.checked_sub(LineCount::new(20))
    );
}

#[test]
fn show_more_on_a_trailing_region_reveals_its_prefix_and_moves_the_separator_below() {
    let (diff, old, new) = three_gap_diff();
    let trailing = regions(&diff)[2];
    let mut expandable = ExpandableDiff::new(diff, old, new);

    let expanded = expandable
        .expand(
            trailing.id,
            ContextExpansion::ShowMore {
                line_count: LineCount::new(10),
            },
        )
        .unwrap();

    assert_eq!(expanded.inserted.count(), LineCount::new(10));
    let first_revealed = &expanded.diff.lines[expanded.inserted.start().index() as usize];
    assert_eq!(
        first_revealed.new_line_position,
        Some(trailing.new_start_line)
    );
    let separator = expanded
        .diff
        .lines
        .iter()
        .find_map(|line| {
            line.context_region
                .filter(|region| region.id == trailing.id)
        })
        .unwrap();
    assert_eq!(
        Some(separator.line_count),
        trailing.line_count.checked_sub(LineCount::new(10))
    );
    assert_eq!(
        Some(separator.new_start_line),
        trailing.new_start_line.checked_add(LineCount::new(10))
    );
    assert!(
        expanded
            .diff
            .lines
            .last()
            .unwrap()
            .context_region
            .is_some_and(|region| region.id == trailing.id),
        "the reduced separator stays below the revealed prefix at the end of the diff"
    );
}

#[test]
fn show_all_or_show_more_past_the_region_reveals_everything_and_removes_the_separator() {
    let (diff, old, new) = three_gap_diff();
    let region = regions(&diff)[0];
    let before_len = diff.lines.len();
    for expansion in [
        ContextExpansion::ShowAll,
        ContextExpansion::ShowMore {
            line_count: region.line_count.saturating_add(LineCount::new(10)),
        },
    ] {
        let mut expandable = ExpandableDiff::new(diff.clone(), old.clone(), new.clone());
        let expanded = expandable.expand(region.id, expansion).unwrap();

        assert_eq!(expanded.inserted.start(), LinePosition::START);
        assert_eq!(expanded.inserted.count(), region.line_count);
        assert_eq!(
            expanded.diff.lines.len(),
            before_len - 1 + region.line_count.to_usize()
        );
        assert!(
            expanded
                .diff
                .lines
                .iter()
                .all(|line| line.context_region.is_none_or(|item| item.id != region.id))
        );
        assert_eq!(
            expanded.diff.lines[0].new_line_position,
            Some(region.new_start_line)
        );
        let revealed = LineSpan::new(region.new_start_line, region.line_count).unwrap();
        assert_eq!(
            expanded.diff.lines[region.line_count.to_usize() - 1].new_line_position,
            revealed.last()
        );
    }
}

#[test]
fn expand_all_reveals_every_stable_region_and_is_idempotent() {
    let (diff, old, new) = three_gap_diff();
    let regions = regions(&diff);
    assert_eq!(regions.len(), 3);
    assert_eq!(
        [regions[0].old_start_line, regions[0].new_start_line],
        [LinePosition::START; 2]
    );
    assert_eq!(
        regions[2].old_start_line.checked_add(regions[2].line_count),
        Some(LinePosition::from_index(100))
    );
    assert_eq!(
        regions[2].new_start_line.checked_add(regions[2].line_count),
        Some(LinePosition::from_index(100))
    );
    assert_eq!(
        regions
            .iter()
            .map(|region| region.id)
            .collect::<HashSet<_>>()
            .len(),
        3
    );
    let mut expandable = ExpandableDiff::new(diff, old, new);

    let expanded = expandable.expand_all().unwrap();

    assert!(
        expanded
            .diff
            .lines
            .iter()
            .all(|line| line.context_region.is_none())
    );
    assert_eq!(expanded.diff.lines.len(), 102);
    let again = expandable.expand_all().unwrap();
    assert_eq!(again.inserted.count(), LineCount::ZERO);
}

#[test]
fn invalid_requests_are_typed_errors_and_leave_the_diff_unchanged() {
    let (diff, old, new) = three_gap_diff();
    let region = regions(&diff)[1];
    let mut expandable = ExpandableDiff::new(diff, old, new);

    assert_eq!(
        expandable
            .expand(
                region.id,
                ContextExpansion::ShowMore {
                    line_count: LineCount::ZERO
                }
            )
            .unwrap_err(),
        ContextExpansionError::InvalidLineCount
    );
    let stale = expandable
        .expand(region.id, ContextExpansion::ShowAll)
        .unwrap();
    assert_eq!(stale.inserted.count(), region.line_count);
    assert_eq!(
        expandable
            .expand(region.id, ContextExpansion::ShowAll)
            .unwrap_err(),
        ContextExpansionError::UnknownRegion {
            region_id: region.id
        }
    );
    assert_eq!(expandable.diff().lines.len(), stale.diff.lines.len());
}
