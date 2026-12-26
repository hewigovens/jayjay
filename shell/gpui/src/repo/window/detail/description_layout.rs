use gpui::{App, Hsla, SharedString, TextRun, Window, font, px};

use super::header::card;
use crate::app::fonts;
use crate::app::theme::Theme;

pub(super) const BODY_FONT: f32 = 12.;
/// AppKit's natural leading, so the collapsed cap fits two lines as in SwiftUI.
const BODY_LINE_HEIGHT: f32 = 1.25;
pub(super) const COLUMN_GAP: f32 = 24.;
const MIN_EXPANDED_HEIGHT: f32 = 160.;

/// How an expanded description shares the pane with its details card and the diff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DescriptionLayout {
    pub card_beside_text: bool,
    /// Too long for the header, so it opens over the files and diff.
    pub in_panel: bool,
    pub body_height: f32,
}

impl DescriptionLayout {
    /// `text_height` is the height of the whole body wrapped at a width.
    fn new(
        width: f32,
        card: (f32, f32),
        minimum_text_width: f32,
        pane_height: f32,
        text_height: impl Fn(f32) -> f32,
    ) -> Self {
        let (card_width, card_height) = card;
        let header_height = (pane_height * 0.4).max(MIN_EXPANDED_HEIGHT);
        let beside = Some(width - card_width)
            .filter(|text_width| *text_width >= minimum_text_width)
            .map(&text_height)
            .filter(|height| *height >= card_height);
        let in_panel = beside.unwrap_or_else(|| text_height(width)) > header_height;
        Self {
            card_beside_text: beside.is_some(),
            in_panel,
            body_height: if in_panel {
                header_height.max(pane_height * 0.6)
            } else {
                header_height
            },
        }
    }
}

#[derive(PartialEq)]
pub(super) struct Measurement {
    body: SharedString,
    width: f32,
    card: (f32, f32),
    pane_height: f32,
    font: String,
    font_size: f32,
    line_height: f32,
}

impl Measurement {
    pub fn new(
        body: SharedString,
        width: f32,
        card_height: f32,
        pane_height: f32,
        t: &Theme,
        window: &Window,
    ) -> Self {
        Self {
            body,
            width,
            card: (card::width(t) + t.scaled_font_size(COLUMN_GAP), card_height),
            pane_height,
            font: fonts::interface(),
            font_size: t.scaled_font_size(BODY_FONT),
            line_height: body_line_height(t, window),
        }
    }

    pub fn layout(&self, window: &Window, cx: &App) -> DescriptionLayout {
        let body = &self.body;
        // The start of a huge message is enough to overflow any pane.
        let text = body.char_indices().nth(20_000).map_or_else(
            || body.clone(),
            |(ix, _)| SharedString::from(body[..ix].to_owned()),
        );
        let size = px(self.font_size);
        let run = TextRun {
            len: text.len(),
            font: font(self.font.clone()),
            color: Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text_height = |width: f32| {
            if text.is_empty() {
                return 0.;
            }
            let lines = window
                .text_system()
                .shape_text(
                    text.clone(),
                    size,
                    std::slice::from_ref(&run),
                    Some(px(width)),
                    None,
                )
                .map_or(0, |lines| {
                    lines
                        .iter()
                        .map(|line| line.wrap_boundaries().len() + 1)
                        .sum()
                });
            lines as f32 * self.line_height
        };
        DescriptionLayout::new(
            self.width,
            self.card,
            wrapped_line_width(size, cx),
            self.pane_height,
            text_height,
        )
    }
}

pub(super) fn body_line_height(t: &Theme, window: &Window) -> f32 {
    window
        .pixel_snap(px(t.scaled_font_size(BODY_FONT) * BODY_LINE_HEIGHT))
        .into()
}

/// Room for a line hard-wrapped at 72 columns.
fn wrapped_line_width(size: gpui::Pixels, cx: &App) -> f32 {
    let sample = "the quick brown fox jumps over the lazy dog";
    let width = fonts::ui_text_width(cx, sample, size);
    f32::from(width) / sample.len() as f32 * 72.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn panel_threshold_uses_the_drawn_line_height(cx: &mut gpui::TestAppContext) {
        cx.add_empty_window().update(|window, cx| {
            let mut t = Theme::light();
            t.font_size = 13.;
            let body = vec!["line"; 20].join("\n");
            let height = f32::from(window.pixel_snap(px(16.25))) * 20.;
            for offset in [-1., 1.] {
                let pane = (height + offset) / 0.4;
                let input = Measurement::new(body.clone().into(), 400., 120., pane, &t, window);
                let layout = input.layout(window, cx);
                assert_eq!(layout.in_panel, offset < 0.);
            }
        });
    }

    /// A body that wraps to `area / width`.
    fn layout(width: f32, area: f32, card_height: f32) -> DescriptionLayout {
        DescriptionLayout::new(width, (364., card_height), 450., 1000., |width| {
            area / width
        })
    }

    #[test]
    fn the_card_stands_beside_text_at_least_as_tall() {
        assert!(layout(864., 50_000., 100.).card_beside_text);
        assert!(!layout(864., 49_000., 100.).card_beside_text);
        assert!(!layout(800., 90_000., 100.).card_beside_text, "too narrow");
    }

    #[test]
    fn text_opens_in_a_panel_once_it_overflows_at_the_width_it_gets() {
        // 400 px at full width, but 691 px beside the card.
        let beside = layout(864., 345_600., 100.);
        assert!(beside.card_beside_text && beside.in_panel);
        assert_eq!(beside.body_height, 600.);

        // The card is taller than the text beside it, so the text keeps the full width and fits.
        let below = layout(864., 345_600., 700.);
        assert!(!below.card_beside_text && !below.in_panel);
        assert_eq!(below.body_height, 400.);
    }
}
