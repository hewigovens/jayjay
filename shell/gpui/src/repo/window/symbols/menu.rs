use std::sync::Arc;

use gpui::Context;

use super::state::DiffPointer;
use crate::repo::window::RepoWindow;
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::ui::icons::glyph;

impl RepoWindow {
    pub(crate) fn open_diff_text_menu(&mut self, pointer: &DiffPointer, cx: &mut Context<Self>) {
        let in_selection = self.diff.selection.is_some_and(|selection| {
            selection.side == pointer.at.side
                && selection
                    .col_range_for(pointer.at.ix, usize::MAX)
                    .is_some_and(|cols| cols.contains(&pointer.col))
        });
        if !pointer.on_text {
            self.diff.selection = None;
        } else if !in_selection {
            self.select_word(pointer, cx);
        }
        let mut items = Vec::new();
        if let Some(click) = self.pointed_symbol(pointer, cx) {
            items.push(ContextMenuItem::new(
                jayjay_i18n::menu::go_to_definition(),
                glyph::ARROW_CIRCLE_RIGHT,
                ContextAction::FindSymbol(Arc::new(click)),
            ));
        }
        items.push(ContextMenuItem::new(
            jayjay_i18n::menu::find_ellipsis(),
            glyph::SEARCH,
            ContextAction::FindSelection,
        ));
        self.open_context_menu(pointer.position, items, cx);
    }

    pub(crate) fn find_selection(&mut self, cx: &mut Context<Self>) {
        let text = self
            .selected_diff_text(cx)
            .filter(|text| !text.contains('\n'));
        match text {
            Some(text) => self.find_text(&text, cx),
            None => self.open_find(cx),
        }
    }

    /// Follows the pointer over a diff, underlining the name a click would look up while the modifier is held.
    pub(crate) fn point_at_symbol(
        &mut self,
        pointer: Option<DiffPointer>,
        linking: bool,
        cx: &mut Context<Self>,
    ) {
        self.symbols.pointer = pointer;
        self.set_symbol_linking(linking, cx);
    }

    pub(crate) fn set_symbol_linking(&mut self, linking: bool, cx: &mut Context<Self>) {
        let hovered = self
            .symbols
            .pointer
            .as_ref()
            .filter(|_| linking)
            .and_then(|pointer| {
                let cols = self.pointed_name(pointer, cx)?.cols;
                Some((pointer.path.clone(), pointer.at, cols))
            });
        if self.symbols.hovered != hovered {
            self.symbols.hovered = hovered;
            cx.notify();
        }
    }
}
