use super::view::ShortcutSettings;
use crate::app::config;
use crate::app::theme::{Theme, ui_size};
use crate::ui::primitives::Activate as _;
use crate::ui::search_field::search_field;
use crate::ui::segmented::{segment, segmented};
use gpui::{Context, Div, ParentElement, Stateful, Styled, div};
use jayjay_i18n::shortcuts;

const SEGMENT_WIDTH: f32 = 86.;

impl ShortcutSettings {
    pub(super) fn filter_bar(&self, t: &Theme, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(ui_size(10.))
            .child(
                search_field("shortcuts-query", self.query.clone(), t)
                    .flex_1()
                    .min_w_0(),
            )
            .child(segmented(
                [
                    ("shortcuts-all", shortcuts::all(), false),
                    ("shortcuts-modified", shortcuts::modified(), true),
                ]
                .map(|(id, label, modified_only)| {
                    segment(id, label, self.modified_only == modified_only, t)
                        .w(ui_size(SEGMENT_WIDTH))
                        .on_activate(cx.listener(move |this, _, _, cx| {
                            this.modified_only = modified_only;
                            cx.notify();
                        }))
                }),
                t,
            ))
    }

    pub(super) fn reset_all_button(t: &Theme, cx: &Context<Self>) -> Stateful<Div> {
        Self::button(
            "shortcuts-reset-all",
            shortcuts::reset_all(),
            t,
            cx,
            |this, _, cx| {
                let mut overrides = config::current(cx).shortcut_overrides();
                overrides.reset_all();
                Self::save(&overrides, cx);
                this.cancel(cx);
            },
        )
    }
}
