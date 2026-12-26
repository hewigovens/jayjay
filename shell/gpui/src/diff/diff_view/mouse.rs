use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Context, InteractiveElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels};

use super::source_rows::{LinePosition, SourceRows};
use crate::diff::line::CODE_INSET;
use crate::repo::window::{DiffPointer, PanelBoundsSlot, RepoWindow};

fn pixel_to_col(slot: &PanelBoundsSlot, x: Pixels, advance: Pixels) -> usize {
    let Some(bounds) = slot.get() else {
        return 0;
    };
    let local = (f32::from(x) - f32::from(bounds.origin.x) - CODE_INSET).max(0.);
    (local / f32::from(advance)).floor() as usize
}

/// The line a content cell shows, and how a pointer position in it maps to a column.
pub(super) struct SelectionCell {
    pub(super) path: Arc<str>,
    pub(super) rows: SourceRows,
    pub(super) at: LinePosition,
    pub(super) advance: Pixels,
    /// The display cells of the line that this row shows.
    pub(super) cols: Range<usize>,
    pub(super) bounds: PanelBoundsSlot,
    /// Off for a stacked file the selection does not belong to, so a drag out of another file leaves it alone.
    pub(super) extends: bool,
}

impl SelectionCell {
    fn pointer(&self, position: gpui::Point<Pixels>) -> DiffPointer {
        let col = self.cols.start + pixel_to_col(&self.bounds, position.x, self.advance);
        DiffPointer {
            path: self.path.clone(),
            rows: self.rows.clone(),
            at: self.at,
            col,
            on_text: self.cols.contains(&col),
            position,
        }
    }
}

// mouse_down (single → start, double → word, modified → definition, right → menu) + mouse_move (drag-extend); bound to a single side so old/new sbs panels stay independent.
pub(super) fn attach_selection_handlers<E>(
    elem: E,
    cell: SelectionCell,
    cx: &mut Context<RepoWindow>,
) -> E
where
    E: InteractiveElement + 'static,
{
    let cell = Rc::new(cell);
    let (left, right) = (cell.clone(), cell.clone());
    elem.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |v, ev: &MouseDownEvent, _, cx| {
            let pointer = left.pointer(ev.position);
            let (at, col) = (pointer.at, pointer.col);
            if ev.click_count >= 2 {
                v.select_word(&pointer, cx);
            } else if !(ev.modifiers.secondary(cx) && v.find_pointed_symbol(&pointer, cx)) {
                v.start_diff_selection(at.ix, col, at.side, cx);
            }
            v.symbols.pressed_at = Some(ev.position);
        }),
    )
    .on_mouse_down(
        MouseButton::Right,
        cx.listener(move |v, ev: &MouseDownEvent, _, cx| {
            v.symbols.pressed_at = Some(ev.position);
            v.open_diff_text_menu(&right.pointer(ev.position), cx);
        }),
    )
    .on_mouse_move(cx.listener(move |v, ev: &MouseMoveEvent, _, cx| {
        let pointer = cell.pointer(ev.position);
        let (at, col) = (pointer.at, pointer.col);
        v.point_at_symbol(Some(pointer), ev.modifiers.secondary(cx), cx);
        if cell.extends && ev.pressed_button == Some(MouseButton::Left) {
            v.extend_diff_selection(at.ix, col, at.side, cx);
        }
    }))
}
