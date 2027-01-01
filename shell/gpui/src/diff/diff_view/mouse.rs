use gpui::{Context, InteractiveElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels};
use jayjay_core::diff::{ColumnCount, FilePosition};

use crate::diff::SbsSide;
use crate::diff::line::CODE_INSET;
use crate::repo::window::{PanelBoundsSlot, RepoWindow};

/// The place in the diff where a content cell starts, and how a pointer position in it maps to a column.
#[derive(Clone)]
pub(super) struct SelectionCell {
    pub(super) start: FilePosition,
    pub(super) side: SbsSide,
    pub(super) advance: Pixels,
    pub(super) bounds: PanelBoundsSlot,
    /// Off for a stacked file the selection does not belong to, so a drag out of another file leaves it alone.
    pub(super) extends: bool,
}

impl SelectionCell {
    /// The place under a pointer at `x`, or where the cell starts until it has been laid out.
    fn position_at(&self, x: Pixels) -> Option<FilePosition> {
        let columns = self.bounds.get().map_or(ColumnCount::ZERO, |bounds| {
            let offset = f32::from(x) - f32::from(bounds.origin.x) - CODE_INSET;
            ColumnCount::new((offset.max(0.) / f32::from(self.advance)).floor() as u32)
        });
        self.start.advance_columns(columns)
    }
}

// mouse_down (single → start, double → word) + mouse_move (drag-extend); bound to a single side so old/new sbs panels stay independent.
pub(super) fn attach_selection_handlers<E>(
    elem: E,
    cell: SelectionCell,
    cx: &mut Context<RepoWindow>,
) -> E
where
    E: InteractiveElement + 'static,
{
    let down_cell = cell.clone();
    elem.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |v, ev: &MouseDownEvent, _, cx| {
            let Some(position) = down_cell.position_at(ev.position.x) else {
                return;
            };
            if ev.click_count >= 2 {
                v.select_word(position, down_cell.side, cx);
            } else {
                v.start_diff_selection(position, down_cell.side, cx);
            }
        }),
    )
    .on_mouse_move(cx.listener(move |v, ev: &MouseMoveEvent, _, cx| {
        if !cell.extends || ev.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let Some(position) = cell.position_at(ev.position.x) else {
            return;
        };
        v.extend_diff_selection(position, cell.side, cx);
    }))
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::*;

    #[test]
    fn a_pointer_lands_on_a_column_counted_from_where_the_cell_starts() {
        let wrapped_row = FilePosition::from_indexes(3, 40);
        let cell = SelectionCell {
            start: wrapped_row,
            side: SbsSide::Unified,
            advance: px(8.),
            bounds: PanelBoundsSlot::default(),
            extends: true,
        };
        assert_eq!(
            cell.position_at(px(500.)),
            Some(wrapped_row),
            "not laid out"
        );

        let left = 100.;
        let bounds = Bounds::new(point(px(left), px(0.)), size(px(400.), px(20.)));
        cell.bounds.set(Some(bounds));
        let text = left + CODE_INSET;
        for (x, column) in [
            (left - 30., 40),
            (text, 40),
            (text + 7., 40),
            (text + 8., 41),
            (text + 20., 42),
        ] {
            let expected = FilePosition::from_indexes(3, column);
            assert_eq!(cell.position_at(px(x)), Some(expected), "at {x}");
        }
    }
}
