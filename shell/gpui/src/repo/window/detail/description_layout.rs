use gpui::{App, Hsla, SharedString, TextRun, Window, font, px};

use jayjay_core::{ChangeInfo, DescriptionLayout, DescriptionPane};

use super::header::card;
use crate::app::fonts;
use crate::app::theme::Theme;

pub(super) const BODY_FONT: f32 = 12.;
/// AppKit's natural leading, so the collapsed cap fits two lines as in SwiftUI.
const BODY_LINE_HEIGHT: f32 = 1.25;

#[derive(PartialEq)]
pub(super) struct Measurement {
    body: SharedString,
    pane: DescriptionPane,
    font: String,
    font_size: f32,
    line_height: f32,
}

impl Measurement {
    pub fn new(
        change: &ChangeInfo,
        body: SharedString,
        (width, height): (f32, f32),
        t: &Theme,
        window: &Window,
        cx: &App,
    ) -> Self {
        let font_size = t.scaled_font_size(BODY_FONT);
        Self {
            body,
            pane: DescriptionPane {
                width,
                height,
                details_scale: t.details_scale(),
                card_height: card::height(change, t),
                character_width: average_character_width(px(font_size), cx),
                allows_panel: true,
            },
            font: fonts::interface(),
            font_size,
            line_height: body_line_height(t, window),
        }
    }

    pub fn layout(&self, window: &Window) -> DescriptionLayout {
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
        self.pane.layout(
            self.pane.text_width_beside_card().map(text_height),
            text_height(self.pane.width),
        )
    }
}

pub(super) fn body_line_height(t: &Theme, window: &Window) -> f32 {
    window
        .pixel_snap(px(t.scaled_font_size(BODY_FONT) * BODY_LINE_HEIGHT))
        .into()
}

fn average_character_width(size: gpui::Pixels, cx: &App) -> f32 {
    let sample = "the quick brown fox jumps over the lazy dog";
    f32::from(fonts::ui_text_width(cx, sample, size)) / sample.len() as f32
}
