use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{HunkType, LinePosition, LineSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiffEditDestination {
    RemoveFromSource,
    MoveToWorkingCopy,
    NewParent,
    NewChild,
    NewParallel,
}

/// Consecutive lines of a full diff to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffEditSpan {
    pub lines: LineSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffEditFileSelection {
    pub path: String,
    pub old_path: Option<String>,
    pub old_content: Option<String>,
    pub new_content: Option<String>,
    pub hunk_type: HunkType,
    #[serde(
        rename = "line_ranges",
        serialize_with = "LineRange::serialize_spans",
        deserialize_with = "LineRange::deserialize_spans"
    )]
    pub line_spans: Vec<DiffEditSpan>,
}

/// A `DiffEditSpan` in JSON, which names the first and the last line.
#[derive(Serialize, Deserialize)]
struct LineRange {
    start_line: LinePosition,
    end_line: LinePosition,
}

impl LineRange {
    /// An empty span selects nothing, so it is left out.
    fn serialize_spans<S: Serializer>(
        spans: &[DiffEditSpan],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(spans.iter().filter_map(|span| {
            Some(Self {
                start_line: span.lines.start(),
                end_line: span.lines.last()?,
            })
        }))
    }

    fn deserialize_spans<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<DiffEditSpan>, D::Error> {
        let ranges = Vec::<Self>::deserialize(deserializer)?;
        Ok(ranges
            .into_iter()
            .map(|range| DiffEditSpan {
                lines: LineSpan::through(range.start_line, range.end_line),
            })
            .collect())
    }
}

/// Collapses sorted, deduplicated lines into the contiguous spans the tree rewrite applies.
pub fn diff_edit_spans(mut lines: Vec<LinePosition>) -> Vec<DiffEditSpan> {
    lines.sort_unstable();
    lines.dedup();
    let mut spans: Vec<DiffEditSpan> = Vec::new();
    for line in lines {
        match spans.last_mut() {
            Some(span) if span.lines.last().and_then(LinePosition::next) == Some(line) => {
                span.lines = LineSpan::through(span.lines.start(), line);
            }
            _ => spans.push(DiffEditSpan {
                lines: LineSpan::through(line, line),
            }),
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesces_sorted_unique_line_spans() {
        let lines = [5, 2, 3, 3, 9].map(LinePosition::from_index);
        let spans = diff_edit_spans(lines.to_vec());
        assert_eq!(
            spans,
            [2..4, 5..6, 9..10].map(|lines| DiffEditSpan {
                lines: LineSpan::from_indexes(lines)
            })
        );
    }

    #[test]
    fn a_selection_is_sent_as_ranges_of_line_numbers() {
        let lines = [2, 3, 9].map(LinePosition::from_index);
        let selection = DiffEditFileSelection {
            path: "test.txt".to_owned(),
            old_path: None,
            old_content: None,
            new_content: None,
            hunk_type: HunkType::Modified,
            line_spans: diff_edit_spans(lines.to_vec()),
        };
        let sent = serde_json::to_value(&selection).unwrap();
        assert_eq!(
            sent["line_ranges"],
            serde_json::json!([
                {"start_line": 3, "end_line": 4},
                {"start_line": 10, "end_line": 10},
            ])
        );
        let received: DiffEditFileSelection = serde_json::from_value(sent).unwrap();
        assert_eq!(received.line_spans, selection.line_spans);
    }
}
