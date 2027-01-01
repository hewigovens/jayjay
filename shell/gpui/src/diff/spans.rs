use std::ops::Range;

use gpui::{
    AnyElement, HighlightStyle, InteractiveElement, IntoElement, ParentElement, SharedString,
    StyledText, div, rgb,
};
use jayjay_core::diff::{ColumnPosition, DiffSpan, DiffSpanStyle, GraphemeCell, TAB_SPACES};

use super::find_highlights::{FindMatchKind, FindRowMatch};
use crate::app::theme::Theme;
use crate::ui::primitives::HelpTag;

const REFLOWED_TEXT_FADE: f32 = 0.4;

pub fn line_text(
    spans: &[DiffSpan],
    base_fg: u32,
    line_style: DiffSpanStyle,
    reflowed: bool,
    theme: &Theme,
    matches: &[FindRowMatch],
) -> AnyElement {
    let (text, highlights) = highlighted_text(spans, base_fg, line_style, reflowed, theme, matches);
    let text = SharedString::from(text);
    let line = StyledText::new(text.clone()).with_highlights(highlights);
    match spans.iter().find_map(|span| span.tooltip.as_ref()) {
        Some(tooltip) => div()
            .id(SharedString::from(format!(
                "file-size-{line_style:?}-{tooltip}-{text}"
            )))
            .help(tooltip.clone())
            .child(line)
            .into_any_element(),
        None => line.into_any_element(),
    }
}

fn highlighted_text(
    spans: &[DiffSpan],
    base_fg: u32,
    line_style: DiffSpanStyle,
    reflowed: bool,
    theme: &Theme,
    matches: &[FindRowMatch],
) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    let match_style = |kind| {
        let (fg, bg) = match kind {
            FindMatchKind::Current => (theme.find_match_fg, theme.find_match_bg),
            FindMatchKind::Other => (theme.find_other_match_fg, theme.find_other_match_bg),
        };
        HighlightStyle {
            color: Some(rgb(fg).into()),
            background_color: Some(rgb(bg).into()),
            ..Default::default()
        }
    };
    let mut line = String::new();
    let mut highlights = Vec::with_capacity(spans.len());
    let mut column = ColumnPosition::START;
    for span in spans {
        let style = HighlightStyle {
            color: Some(rgb(theme.syntax.color(span.token).unwrap_or(base_fg)).into()),
            background_color: word_bg(line_style, span.style, theme).map(|bg| rgb(bg).into()),
            fade_out: reflowed.then_some(REFLOWED_TEXT_FADE),
            ..Default::default()
        };
        for (part, kind) in split_at_matches(&span.text, &mut column, matches) {
            let start = line.len();
            // DirectWrite gives a tab no advance.
            if part.contains('\t') {
                line.push_str(&part.replace('\t', TAB_SPACES));
            } else {
                line.push_str(part);
            }
            highlights.push((start..line.len(), kind.map_or(style, match_style)));
        }
    }
    (line, highlights)
}

/// Splits a span that starts at `column` of its row wherever a match starts or ends, and moves `column` past it.
fn split_at_matches<'a>(
    text: &'a str,
    column: &mut ColumnPosition,
    matches: &[FindRowMatch],
) -> Vec<(&'a str, Option<FindMatchKind>)> {
    if matches.is_empty() {
        return vec![(text, None)];
    }
    let mut runs: Vec<(Range<usize>, Option<FindMatchKind>)> = Vec::new();
    let mut end = 0;
    for cell in GraphemeCell::all_in(text, *column) {
        let start = end;
        end += cell.text.len();
        let kind = matches
            .iter()
            .filter(|found| found.cols.contains(cell.columns.start()))
            .map(|found| found.kind)
            .max();
        *column = cell.columns.end();
        match runs.last_mut() {
            Some((run, last)) if *last == kind => run.end = end,
            _ => runs.push((start..end, kind)),
        }
    }
    runs.into_iter()
        .map(|(run, kind)| (&text[run], kind))
        .collect()
}

pub fn word_bg(line_style: DiffSpanStyle, span_style: DiffSpanStyle, theme: &Theme) -> Option<u32> {
    match (line_style, span_style) {
        (DiffSpanStyle::Added, DiffSpanStyle::Added) => Some(theme.diff_added_word_bg),
        (DiffSpanStyle::Removed, DiffSpanStyle::Removed) => Some(theme.diff_removed_word_bg),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use jayjay_core::diff::{ColumnCount, FileDiff, SyntaxToken, wrap_diff_lines};

    use super::super::SbsSide;
    use super::super::find_highlights::{FindHighlights, FindMatchIndex, FindResults};
    use super::*;

    fn span(text: &str, style: DiffSpanStyle) -> DiffSpan {
        DiffSpan {
            text: text.to_owned(),
            style,
            token: SyntaxToken::Plain,
            tooltip: None,
        }
    }

    /// The text and background each run of a line is drawn with, for every row it wraps to at `cols`, once next is pressed `advances` times.
    fn drawn(
        spans: &[DiffSpan],
        query: &str,
        advances: usize,
        cols: ColumnCount,
    ) -> Vec<Vec<(String, Option<u32>)>> {
        let theme = Theme::light();
        let mut diff = jayjay_core::diff::compute_file_diff("a.txt", "", "x\n", false);
        diff.lines[0].spans = spans.to_vec();
        let diff: Arc<FileDiff> = Arc::new(diff);
        let results = Arc::new(FindResults::new(diff.clone(), &diff.lines, query));
        let current = (0..advances).fold(FindMatchIndex::FIRST, |index, _| results.after(index));
        let find = FindHighlights { results, current };
        let backgrounds = [
            theme.diff_added_word_bg,
            theme.find_match_bg,
            theme.find_other_match_bg,
        ];
        wrap_diff_lines(&diff.lines, cols, ColumnCount::ZERO)
            .iter()
            .map(|row| {
                let matches = find.in_row(row.line_position, SbsSide::Unified, row.columns);
                let (text, highlights) = highlighted_text(
                    &row.line.spans,
                    theme.fg,
                    DiffSpanStyle::Added,
                    false,
                    &theme,
                    &matches,
                );
                highlights
                    .into_iter()
                    .map(|(range, style)| {
                        let bg = style.background_color.map(|drawn| {
                            *backgrounds
                                .iter()
                                .find(|bg| gpui::Hsla::from(rgb(**bg)) == drawn)
                                .expect("a known background")
                        });
                        (text[range].to_owned(), bg)
                    })
                    .collect()
            })
            .collect()
    }

    fn run(text: &str, bg: Option<u32>) -> (String, Option<u32>) {
        (text.to_owned(), bg)
    }

    #[test]
    fn a_match_across_spans_keeps_the_colours_around_it_and_expands_tabs() {
        let theme = Theme::light();
        let spans = [
            span("\tlet ", DiffSpanStyle::Unchanged),
            span("café", DiffSpanStyle::Added),
            span("(中", DiffSpanStyle::Unchanged),
            span("文)", DiffSpanStyle::Unchanged),
        ];
        let find_bg = Some(theme.find_match_bg);
        assert_eq!(
            drawn(&spans, "FÉ(中", 0, ColumnCount::new(120)),
            [[
                run(&format!("{TAB_SPACES}let "), None),
                run("ca", Some(theme.diff_added_word_bg)),
                run("fé", find_bg),
                run("(中", find_bg),
                run("文)", None),
            ]]
        );
    }

    #[test]
    fn a_match_across_a_soft_wrap_is_drawn_on_both_rows() {
        let find_bg = Some(Theme::light().find_match_bg);
        let spans = [span("0123456中文ab", DiffSpanStyle::Unchanged)];
        assert_eq!(
            drawn(&spans, "6中文a", 0, ColumnCount::new(9)),
            [
                vec![run("012345", None), run("6中", find_bg)],
                vec![run("文a", find_bg), run("b", None)],
            ]
        );
    }

    #[test]
    fn only_the_current_match_on_a_line_is_drawn_as_current() {
        let theme = Theme::light();
        let spans = [span("aa", DiffSpanStyle::Unchanged)];
        assert_eq!(
            drawn(&spans, "a", 1, ColumnCount::new(120)),
            [[
                run("a", Some(theme.find_other_match_bg)),
                run("a", Some(theme.find_match_bg)),
            ]]
        );
    }
}
