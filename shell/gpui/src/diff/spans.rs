use std::ops::Range;

use gpui::{
    AnyElement, HighlightStyle, InteractiveElement, IntoElement, ParentElement, SharedString,
    StyledText, div, rgb,
};
use jayjay_core::diff::{DiffSpan, DiffSpanStyle, TAB_SPACES};

use crate::app::theme::Theme;
use crate::ui::primitives::HelpTag;

const REFLOWED_TEXT_FADE: f32 = 0.4;

pub fn line_text(
    spans: &[DiffSpan],
    base_fg: u32,
    line_style: DiffSpanStyle,
    reflowed: bool,
    theme: &Theme,
    find_query: Option<&str>,
) -> AnyElement {
    let (text, highlights) =
        highlighted_text(spans, base_fg, line_style, reflowed, theme, find_query);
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
    find_query: Option<&str>,
) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    let query = find_query.map(str::to_lowercase);
    let find_match = HighlightStyle {
        color: Some(rgb(theme.find_match_fg).into()),
        background_color: Some(rgb(theme.find_match_bg).into()),
        ..Default::default()
    };
    let mut line = String::new();
    let mut highlights = Vec::with_capacity(spans.len());
    for span in spans {
        let style = HighlightStyle {
            color: Some(rgb(theme.syntax.color(span.token).unwrap_or(base_fg)).into()),
            background_color: word_bg(line_style, span.style, theme).map(|bg| rgb(bg).into()),
            fade_out: reflowed.then_some(REFLOWED_TEXT_FADE),
            ..Default::default()
        };
        // DirectWrite gives a tab no advance.
        let start = line.len();
        if span.text.contains('\t') {
            line.push_str(&span.text.replace('\t', TAB_SPACES));
        } else {
            line.push_str(&span.text);
        }
        let mut cursor = start;
        if let Some(query) = &query {
            for range in match_ranges(&line[start..], query) {
                let from = start + range.start;
                let to = start + range.end;
                if cursor < from {
                    highlights.push((cursor..from, style));
                }
                highlights.push((from..to, find_match));
                cursor = to;
            }
        }
        if cursor < line.len() {
            highlights.push((cursor..line.len(), style));
        }
    }
    (line, highlights)
}

fn match_ranges(text: &str, lower_query: &str) -> Vec<Range<usize>> {
    if lower_query.is_empty() {
        return Vec::new();
    }
    if text.is_ascii() {
        return text
            .to_ascii_lowercase()
            .match_indices(lower_query)
            .map(|(i, matched)| i..i + matched.len())
            .collect();
    }
    // A partial match inside a lowercase expansion (İ → i plus combining dot) covers the original character.
    let mut lower = String::with_capacity(text.len());
    let mut source = Vec::with_capacity(text.len());
    for (start, ch) in text.char_indices() {
        lower.extend(ch.to_lowercase());
        source.resize(lower.len(), start..start + ch.len_utf8());
    }
    lower
        .match_indices(lower_query)
        .map(|(i, matched)| source[i].start..source[i + matched.len() - 1].end)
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
    use jayjay_core::diff::SyntaxToken;

    use super::*;

    #[test]
    fn find_ranges_cover_the_original_characters() {
        fn matches<'a>(text: &'a str, query: &str) -> Vec<&'a str> {
            match_ranges(text, query)
                .into_iter()
                .map(|range| &text[range])
                .collect()
        }

        assert_eq!(matches("Hello World", "world"), ["World"]);
        assert!(matches("Hello", "xyz").is_empty());
        assert_eq!(matches("İstanbul", "i"), ["İ"]);
        assert_eq!(matches("İstanbul", "stan"), ["stan"]);
        assert_eq!(matches("café Café", "café"), ["café", "Café"]);
    }

    #[test]
    fn a_line_keeps_each_spans_colours_around_tabs_and_find_matches() {
        let theme = Theme::light();
        let span = |text: &str, style| DiffSpan {
            text: text.to_owned(),
            style,
            token: SyntaxToken::Plain,
            tooltip: None,
        };
        let spans = [
            span("\tlet ", DiffSpanStyle::Unchanged),
            span("café", DiffSpanStyle::Added),
        ];
        let (text, highlights) = highlighted_text(
            &spans,
            theme.fg,
            DiffSpanStyle::Added,
            false,
            &theme,
            Some("FÉ"),
        );

        assert_eq!(text, format!("{TAB_SPACES}let café"));
        let painted: Vec<_> = highlights
            .into_iter()
            .map(|(range, style)| (&text[range], style.background_color))
            .collect();
        let bg = |color: u32| Some(rgb(color).into());
        assert_eq!(
            painted,
            [
                (format!("{TAB_SPACES}let ").as_str(), None),
                ("ca", bg(theme.diff_added_word_bg)),
                ("fé", bg(theme.find_match_bg)),
            ]
        );
    }
}
