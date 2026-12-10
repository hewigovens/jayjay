use gpui::{
    AnyElement, Bounds, InteractiveElement, IntoElement, ParentElement, Pixels, ScrollHandle,
    Styled, canvas, div, fill, point, px, rgba,
};

use super::super::SettingsView;
use super::SettingsItem;
use crate::app::theme::{Theme, ui_size, with_alpha};

impl SettingsItem {
    /// The setting's title, which a search result scrolls to and highlights.
    pub(crate) fn label(self, t: &Theme) -> AnyElement {
        let highlight = rgba(with_alpha(t.selected_accent, 0x40));
        let marker = canvas(
            move |bounds, window, cx| {
                let view = window.root::<SettingsView>().flatten()?;
                let settings = view.read(cx);
                if !settings.search.is_revealed(self) {
                    return None;
                }
                if settings.search.take_pending_scroll() {
                    center(&settings.scroll, bounds);
                    let view = view.entity_id();
                    cx.defer(move |cx| cx.notify(view));
                }
                Some(())
            },
            move |bounds, revealed, window, _| {
                if revealed.is_some() {
                    let radius = ui_size(5.).to_pixels(window.rem_size());
                    window.paint_quad(fill(bounds, highlight).corner_radii(radius));
                }
            },
        )
        .absolute()
        .top(ui_size(-3.))
        .bottom(ui_size(-3.))
        .left(ui_size(-6.))
        .right(ui_size(-6.));
        div()
            .flex()
            .child(
                div()
                    .debug_selector(move || format!("settings-item-{self:?}"))
                    .relative()
                    .min_w_0()
                    .child(marker)
                    .child(self.title()),
            )
            .into_any_element()
    }
}

fn center(scroll: &ScrollHandle, target: Bounds<Pixels>) {
    let offset = scroll.offset();
    let y = offset.y - (target.center().y - scroll.bounds().center().y);
    scroll.set_offset(point(offset.x, y.clamp(-scroll.max_offset().y, px(0.))));
}
