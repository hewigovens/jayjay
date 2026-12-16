use gpui::{Div, Entity, InteractiveElement, ParentElement, Stateful, Styled, div};

use crate::app::theme::{Theme, ui_size};
use crate::ui::icons::{self, glyph};
use crate::ui::text_area::TextArea;

pub(crate) fn search_field(id: &'static str, query: Entity<TextArea>, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .relative()
        .child(query)
        .child(
            div()
                .absolute()
                .left(ui_size(9.))
                .top_0()
                .bottom_0()
                .flex()
                .items_center()
                .child(icons::icon(glyph::SEARCH, 13., t.fg_dim)),
        )
}
