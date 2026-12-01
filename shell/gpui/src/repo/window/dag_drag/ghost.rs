use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, rgb,
};

use super::payload::DagDrag;
use crate::app::theme::{FONT_META, FONT_TAG, Theme, ui_size};
use crate::ui::icons::glyph;
use crate::ui::primitives::{capsule, icon_chip, icon_label};

pub(crate) struct DagDragGhost {
    drag: DagDrag,
}

impl DagDragGhost {
    pub(crate) fn new(drag: DagDrag) -> Self {
        Self { drag }
    }
}

impl Render for DagDragGhost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::app::theme::theme_for_window(window, cx);
        match &self.drag {
            DagDrag::WorkingCopy => drag_outline(
                capsule("@", t.tag_wc_bg, t.tag_wc_fg, FONT_TAG).into_any_element(),
                t.toggle_active_bg,
            ),
            DagDrag::Bookmark { name, .. } => drag_outline(
                icon_chip(
                    glyph::BOOKMARK,
                    name.clone(),
                    t.tag_bookmark_bg,
                    t.tag_bookmark_fg,
                    t.tag_bookmark_icon,
                    FONT_TAG,
                )
                .into_any_element(),
                t.toggle_active_bg,
            ),
            DagDrag::Change { .. } => {
                pill_ghost(glyph::ARROW_UP, self.drag.source_label(), false, t)
            }
            DagDrag::Files(payload) => {
                let label = payload
                    .single_name
                    .clone()
                    .unwrap_or_else(|| jayjay_i18n::repo::file_count(payload.file_count));
                pill_ghost(glyph::FILE_CODE, label, true, t)
            }
            DagDrag::DiffSelection { line_count, .. } => pill_ghost(
                glyph::DIFF,
                jayjay_i18n::repo::line_count(*line_count),
                true,
                t,
            ),
        }
    }
}

fn pill_ghost(icon_glyph: &'static str, label: String, esc_hint: bool, t: &Theme) -> AnyElement {
    let hint = esc_hint.then(|| {
        div()
            .debug_selector(|| "drag-ghost-esc-hint".to_owned())
            .text_size(ui_size(FONT_TAG))
            .text_color(rgb(t.fg_dim))
            .child(jayjay_i18n::repo::esc_to_cancel())
    });
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(6.))
        .px(ui_size(12.))
        .py(ui_size(8.))
        .rounded_full()
        .border_1()
        .border_color(rgb(t.toggle_active_bg))
        .bg(rgb(t.header_bg))
        .text_size(ui_size(FONT_META))
        .text_color(rgb(t.fg))
        .opacity(0.92)
        .child(icon_label(
            icon_glyph,
            SharedString::from(label),
            12.,
            t.selected_accent,
        ))
        .children(hint)
        .into_any_element()
}

fn drag_outline(child: AnyElement, border: u32) -> AnyElement {
    div()
        .rounded_full()
        .border_1()
        .border_color(rgb(border))
        .opacity(0.9)
        .child(child)
        .into_any_element()
}
