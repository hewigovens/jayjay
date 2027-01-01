use std::collections::BTreeSet;

use crate::diff::compute_file_diff_full;
use crate::types::*;

#[derive(Clone, Debug)]
struct RawLine {
    text: String,
    has_newline: bool,
}

#[derive(Debug)]
pub(crate) struct PartitionedSelection {
    pub(crate) selected_text: String,
    pub(crate) selected_exists: bool,
    pub(super) remaining_text: String,
    pub(super) remaining_exists: bool,
    pub(super) selected_changed_lines: LineCount,
}

/// Split a file's diff into its selected and remaining sides for the tree-rewrite flows.
pub(crate) fn partition_file_selection(
    selection: &DiffEditFileSelection,
    ignore_whitespace: bool,
) -> JayResult<PartitionedSelection> {
    partition_file_selection_impl(selection, ignore_whitespace, Output::Trees)
}

pub(crate) fn partition_validated_text_selection(
    selection: &DiffEditFileSelection,
    ignore_whitespace: bool,
) -> JayResult<PartitionedSelection> {
    partition_file_selection_impl(selection, ignore_whitespace, Output::ExternalTool)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Output {
    Trees,
    /// The caller validated the text, and the selected side is the whole edited file the tool hands back, so it keeps changes Ignore Whitespace hides.
    ExternalTool,
}

fn partition_file_selection_impl(
    selection: &DiffEditFileSelection,
    ignore_whitespace: bool,
    output: Output,
) -> JayResult<PartitionedSelection> {
    if selection.hunk_type.has_source() || selection.old_path.is_some() {
        return Err(JayError::Internal {
            message: format!(
                "diff edit does not support renamed or copied path {}",
                selection.path
            ),
        });
    }

    let old_text = selection.old_content.as_deref().unwrap_or_default();
    let new_text = selection.new_content.as_deref().unwrap_or_default();
    if output == Output::Trees
        && (!crate::placeholder::is_editable_text(old_text)
            || !crate::placeholder::is_editable_text(new_text))
    {
        return Err(JayError::Internal {
            message: format!("diff edit only supports textual files: {}", selection.path),
        });
    }

    let old_lines = split_raw_lines(old_text);
    let new_lines = split_raw_lines(new_text);
    let diff = compute_file_diff_full(&selection.path, old_text, new_text, ignore_whitespace);
    let selected_lines = selected_lines(&selection.line_spans);

    let mut selected_result = Vec::new();
    let mut remaining_result = Vec::new();
    let mut selected_changed_lines = LineCount::ZERO;
    let mut total_changed_lines = LineCount::ZERO;

    for (position, line) in LinePosition::all().zip(&diff.lines) {
        let is_selected = selected_lines.contains(&position);
        match line.style {
            crate::diff::DiffSpanStyle::Context | crate::diff::DiffSpanStyle::Unchanged => {
                // Ignore Whitespace can pair differing lines, so the selected tree keeps the parent's text to leave hidden changes unselected.
                let selected_line = match output {
                    Output::Trees => line
                        .old_line_position
                        .map(|line| clone_line(&old_lines, line)),
                    Output::ExternalTool => line
                        .new_line_position
                        .map(|line| clone_line(&new_lines, line)),
                };
                if let Some(selected_line) = selected_line {
                    selected_result.push(selected_line?);
                }
                if let Some(new_line_position) = line.new_line_position {
                    remaining_result.push(clone_line(&new_lines, new_line_position)?);
                }
            }
            crate::diff::DiffSpanStyle::Removed => {
                total_changed_lines = total_changed_lines.saturating_add(LineCount::ONE);
                if is_selected {
                    selected_changed_lines = selected_changed_lines.saturating_add(LineCount::ONE);
                    if let Some(old_line_position) = line.old_line_position {
                        remaining_result.push(clone_line(&old_lines, old_line_position)?);
                    }
                } else if let Some(old_line_position) = line.old_line_position {
                    selected_result.push(clone_line(&old_lines, old_line_position)?);
                }
            }
            crate::diff::DiffSpanStyle::Added => {
                total_changed_lines = total_changed_lines.saturating_add(LineCount::ONE);
                if is_selected {
                    selected_changed_lines = selected_changed_lines.saturating_add(LineCount::ONE);
                    if let Some(new_line_position) = line.new_line_position {
                        selected_result.push(clone_line(&new_lines, new_line_position)?);
                    }
                } else if let Some(new_line_position) = line.new_line_position {
                    remaining_result.push(clone_line(&new_lines, new_line_position)?);
                }
            }
            crate::diff::DiffSpanStyle::Separator => {}
        }
    }

    let selected_exists = match selection.hunk_type {
        HunkType::Added => !selected_changed_lines.is_zero(),
        HunkType::Removed => selected_changed_lines < total_changed_lines,
        HunkType::Modified => selection.old_content.is_some(),
        HunkType::Renamed | HunkType::Copied => false,
    };
    let remaining_exists = match selection.hunk_type {
        HunkType::Added => selected_changed_lines < total_changed_lines,
        HunkType::Removed => !selected_changed_lines.is_zero(),
        HunkType::Modified => selection.old_content.is_some(),
        HunkType::Renamed | HunkType::Copied => false,
    };

    Ok(PartitionedSelection {
        selected_text: join_raw_lines(&selected_result),
        remaining_text: join_raw_lines(&remaining_result),
        selected_exists,
        remaining_exists,
        selected_changed_lines,
    })
}

fn split_raw_lines(text: &str) -> Vec<RawLine> {
    if text.is_empty() {
        return Vec::new();
    }

    text.split_inclusive('\n')
        .map(|segment| {
            let has_newline = segment.ends_with('\n');
            let text = if has_newline {
                segment[..segment.len() - 1].to_owned()
            } else {
                segment.to_owned()
            };
            RawLine { text, has_newline }
        })
        .collect()
}

fn join_raw_lines(lines: &[RawLine]) -> String {
    let mut result = String::new();
    for line in lines {
        result.push_str(&line.text);
        if line.has_newline {
            result.push('\n');
        }
    }
    result
}

fn clone_line(lines: &[RawLine], line_position: LinePosition) -> JayResult<RawLine> {
    lines
        .get(line_position.index() as usize)
        .cloned()
        .ok_or_else(|| JayError::Internal {
            message: format!("missing line {line_position} in diff selection"),
        })
}

fn selected_lines(spans: &[DiffEditSpan]) -> BTreeSet<LinePosition> {
    spans.iter().flat_map(|span| span.lines.lines()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn partition(
        hunk_type: HunkType,
        old_content: Option<&str>,
        new_content: Option<&str>,
        spans: &[LineSpan],
        ignore_whitespace: bool,
    ) -> PartitionedSelection {
        partition_file_selection(
            &selection(hunk_type, old_content, new_content, spans),
            ignore_whitespace,
        )
        .expect("partition selection")
    }

    fn selection(
        hunk_type: HunkType,
        old_content: Option<&str>,
        new_content: Option<&str>,
        spans: &[LineSpan],
    ) -> DiffEditFileSelection {
        DiffEditFileSelection {
            path: "test.txt".to_owned(),
            old_path: None,
            old_content: old_content.map(str::to_owned),
            new_content: new_content.map(str::to_owned),
            hunk_type,
            line_spans: spans.iter().map(|&lines| DiffEditSpan { lines }).collect(),
        }
    }

    #[test]
    fn selecting_added_line_keeps_only_selected_change() {
        let selection = partition(
            HunkType::Modified,
            Some("a\nb\n"),
            Some("a\nx\n"),
            &[LineSpan::through(
                LinePosition::from_index(2),
                LinePosition::from_index(2),
            )],
            false,
        );
        assert_eq!(selection.selected_text, "a\nb\nx\n");
        assert!(selection.selected_exists);
        assert_eq!(selection.selected_changed_lines, LineCount::ONE);
    }

    #[test]
    fn selecting_removed_and_added_lines_replaces_content() {
        let selection = partition(
            HunkType::Modified,
            Some("a\nb\n"),
            Some("a\nx\n"),
            &[LineSpan::through(
                LinePosition::from_index(1),
                LinePosition::from_index(2),
            )],
            false,
        );
        assert_eq!(selection.selected_text, "a\nx\n");
        assert!(selection.selected_exists);
        assert_eq!(selection.selected_changed_lines, LineCount::new(2));
    }

    #[test]
    fn selecting_removed_line_on_deleted_file_produces_absent_selected_tree() {
        let selection = partition(
            HunkType::Removed,
            Some("a\n"),
            None,
            &[LineSpan::through(LinePosition::START, LinePosition::START)],
            false,
        );
        assert_eq!(selection.selected_text, "");
        assert!(!selection.selected_exists);
        assert_eq!(selection.remaining_text, "a\n");
        assert!(selection.remaining_exists);
    }

    #[test]
    fn added_and_removed_files_exist_on_the_side_that_keeps_any_of_their_lines() {
        let exists = |hunk_type, old, new, spans: &[LineSpan]| {
            let selection = partition(hunk_type, old, new, spans, false);
            (selection.selected_exists, selection.remaining_exists)
        };
        let two_lines = Some("a\nb\n");
        assert_eq!(exists(HunkType::Added, None, two_lines, &[]), (false, true));
        assert_eq!(
            exists(
                HunkType::Added,
                None,
                two_lines,
                &[LineSpan::through(
                    LinePosition::START,
                    LinePosition::from_index(1)
                )]
            ),
            (true, false)
        );
        assert_eq!(
            exists(HunkType::Removed, two_lines, None, &[]),
            (true, false)
        );
        assert_eq!(
            exists(
                HunkType::Removed,
                two_lines,
                None,
                &[LineSpan::through(LinePosition::START, LinePosition::START)]
            ),
            (true, true)
        );
    }

    #[test]
    fn selecting_part_of_added_file_keeps_partial_file() {
        let selection = partition(
            HunkType::Added,
            None,
            Some("a\nb\n"),
            &[LineSpan::through(LinePosition::START, LinePosition::START)],
            false,
        );
        assert_eq!(selection.selected_text, "a\n");
        assert!(selection.selected_exists);
        assert_eq!(selection.remaining_text, "b\n");
        assert!(selection.remaining_exists);
    }

    #[test]
    fn hidden_whitespace_change_stays_out_of_the_selected_tree_but_in_external_tool_output() {
        let (old, new) = (Some("{\nbody\n}"), Some("{\n    body\n    added\n}"));
        let trees = partition(
            HunkType::Modified,
            old,
            new,
            &[LineSpan::through(
                LinePosition::from_index(2),
                LinePosition::from_index(2),
            )],
            true,
        );
        assert_eq!(trees.selected_text, "{\nbody\n    added\n}");
        assert_eq!(trees.remaining_text, "{\n    body\n}");
        assert_eq!(trees.selected_changed_lines, LineCount::ONE);

        let external = partition_validated_text_selection(
            &selection(
                HunkType::Modified,
                old,
                new,
                &[LineSpan::through(
                    LinePosition::from_index(2),
                    LinePosition::from_index(2),
                )],
            ),
            true,
        )
        .expect("partition selection");
        assert_eq!(external.selected_text, "{\n    body\n    added\n}");
    }
}
