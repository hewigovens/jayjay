use std::ops::Range;

pub use jayjay_primitives::{
    ColumnCount, ColumnPosition, ColumnSpan, FilePosition, LineCount, LinePosition, LineSpan,
};

use crate::syntax::SyntaxToken;

pub const CONTEXT_LINES: LineCount = LineCount::new(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffSpanStyle {
    Context,
    Added,
    Removed,
    Unchanged,
    /// Collapsed region placeholder — `spans[0].text` contains "N unmodified lines".
    Separator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictLineKind {
    None,
    Start,
    End,
    Section,
    Content,
    Removed,
    Added,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiffSide {
    Old,
    New,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeGroup {
    pub index: u32,
    /// Where the group is in the rendered unified diff.
    pub lines: LineSpan,
    pub anchor_side: DiffSide,
    pub anchor_line: LinePosition,
    pub anchor_excerpt: String,
    pub anchor_context: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DiffSpan {
    pub text: String,
    pub style: DiffSpanStyle,
    pub token: SyntaxToken,
    pub tooltip: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub old_line_position: Option<LinePosition>,
    pub new_line_position: Option<LinePosition>,
    pub style: DiffSpanStyle,
    pub spans: Vec<DiffSpan>,
    pub conflict_kind: ConflictLineKind,
    /// True if this line is the last line on its side and the file has no trailing newline.
    pub no_eof_newline: bool,
    /// Present only for collapsed-context separator lines.
    pub context_region: Option<ContextRegion>,
    /// Set by move detection on a changed row whose code moved unchanged to another hunk.
    pub moved: Option<MovedRow>,
    /// A changed row whose code only moved to another line or indentation.
    pub reflowed: bool,
}

/// The other copy of a moved block starts at `counterpart_line` on the opposite side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovedRow {
    pub counterpart_line: LinePosition,
    pub starts_block: bool,
}

impl DiffLine {
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    pub fn is_changed(&self) -> bool {
        matches!(self.style, DiffSpanStyle::Added | DiffSpanStyle::Removed)
    }

    /// Where the line is in the `side` version of the file, if it is in it.
    pub(crate) fn position_in(&self, side: DiffSide) -> Option<LinePosition> {
        match side {
            DiffSide::Old => self.old_line_position,
            DiffSide::New => self.new_line_position,
        }
    }

    /// Where a changed line is in its version of the file, which is what a note on it records; `None` for unchanged lines.
    pub fn anchor_side_and_position(&self) -> Option<(DiffSide, LinePosition)> {
        match self.style {
            DiffSpanStyle::Removed => self.old_line_position.map(|line| (DiffSide::Old, line)),
            DiffSpanStyle::Added => self.new_line_position.map(|line| (DiffSide::New, line)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextRegion {
    /// Stable identity derived from the region's first line in the full diff.
    pub id: u32,
    pub old_start_line: LinePosition,
    pub new_start_line: LinePosition,
    pub line_count: LineCount,
    /// The collapse-time size; reveals shrink `line_count` but never this, so control layouts stay stable.
    pub initial_line_count: LineCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextExpansion {
    ShowMore { line_count: LineCount },
    ShowAll,
}

#[derive(Debug, Clone)]
pub struct ContextExpansionResult {
    pub diff: FileDiff,
    /// Where the newly visible lines were inserted among the raw diff lines.
    pub inserted: LineSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextExpansionError {
    UnknownRegion { region_id: u32 },
    InvalidLineCount,
    InvalidRegion { region_id: u32 },
    MissingSourceLine { line_position: LinePosition },
    SessionUnavailable,
}

impl std::fmt::Display for ContextExpansionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownRegion { region_id } => {
                write!(f, "context region {region_id} is no longer available")
            }
            Self::InvalidLineCount => f.write_str("context expansion line count must be positive"),
            Self::InvalidRegion { region_id } => {
                write!(f, "context region {region_id} has invalid source bounds")
            }
            Self::MissingSourceLine { line_position } => {
                write!(f, "context source line {line_position} is unavailable")
            }
            Self::SessionUnavailable => f.write_str("context expansion session is unavailable"),
        }
    }
}

impl std::error::Error for ContextExpansionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictBlockSection {
    pub label: String,
    pub marker_line: LinePosition,
    pub content: LineSpan,
    pub kind: ConflictLineKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictBlock {
    pub lines: LineSpan,
    pub sections: Vec<ConflictBlockSection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffDisplayItem {
    Lines { span: LineSpan },
    ConflictBlock { block: ConflictBlock },
}

#[derive(Debug, Clone)]
pub struct FileDiff {
    pub path: String,
    pub language: String,
    pub lines: Vec<DiffLine>,
    pub whitespace_only_hidden: bool,
}

impl FileDiff {
    pub fn line_count(&self) -> LineCount {
        LineCount::from_len(self.lines.len())
    }
}

#[derive(Debug, Clone)]
pub struct CollapsedDiff {
    pub diff: FileDiff,
    /// Maps each collapsed line to its line in the full diff; separator lines have no entry.
    pub collapsed_to_full: Vec<CollapsedLineMapping>,
}

#[derive(Debug, Clone)]
pub struct CollapsedLineMapping {
    pub collapsed_line: LinePosition,
    pub full_line: LinePosition,
}

#[derive(Debug)]
pub(super) struct LineIndex {
    /// Trimmed byte range of each line.
    ranges: Vec<(usize, usize)>,
}

impl LineIndex {
    pub(super) fn from_text(text: &str) -> Self {
        let mut ranges = Vec::new();
        let mut offset = 0;
        for line in text.split('\n') {
            let clean = line.strip_suffix('\r').unwrap_or(line).trim_end();
            ranges.push((offset, offset + clean.len()));
            offset += line.len() + 1;
        }
        // split('\n') leaves a phantom empty final entry when text ends with a newline; drop it so the line count matches `.lines()`.
        if text.ends_with('\n') && ranges.last().is_some_and(|(start, end)| start == end) {
            ranges.pop();
        }
        Self { ranges }
    }

    /// The line containing byte `offset`.
    pub(super) fn line_at(&self, offset: usize) -> LinePosition {
        let after = self.ranges.partition_point(|&(start, _)| start <= offset);
        LinePosition::from_index(after.saturating_sub(1) as u32)
    }

    /// Lines whose non-blank content, less a trailing `,` or `;` separator, lies inside `span`, when at least one does.
    pub(super) fn lines_within(&self, text: &str, span: Range<usize>) -> Option<LineSpan> {
        let first = self.ranges.partition_point(|&(_, end)| end <= span.start);
        let mut covered = (first..self.ranges.len())
            .take_while(|&line| self.ranges[line].0 < span.end)
            .filter(|&line| {
                let (start, end) = self.ranges[line];
                let content = text[start..end].trim_start();
                let item = content.trim_end_matches([',', ';', ' ', '\t']);
                let item_start = end - content.len();
                !item.is_empty() && item_start >= span.start && item_start + item.len() <= span.end
            });
        let first = covered.next()?;
        let last = covered.last().unwrap_or(first);
        let [first, last] = [first, last].map(|line| LinePosition::from_index(line as u32));
        Some(LineSpan::through(first, last))
    }

    pub(super) fn get<'a>(&self, text: &'a str, line: LinePosition) -> Option<(usize, &'a str)> {
        let (start, end) = *self.ranges.get(line.index() as usize)?;
        Some((start, &text[start..end]))
    }
}
