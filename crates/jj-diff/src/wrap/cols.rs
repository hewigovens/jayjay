use crate::types::{ColumnCount, MovedRow};

pub const DEFAULT_WRAP_COLS: ColumnCount = ColumnCount::new(120);
pub const MIN_WRAP_COLS: ColumnCount = ColumnCount::new(8);

/// Wrap columns for a pane of `width` pixels with monospace `advance`.
/// Returns `DEFAULT_WRAP_COLS` for non-positive inputs and clamps to `MIN_WRAP_COLS`.
pub fn wrap_cols_for_width(width: f32, advance: f32) -> ColumnCount {
    if width <= 0. || advance <= 0. {
        return DEFAULT_WRAP_COLS;
    }
    ColumnCount::new((width / advance).floor() as u32)
        .saturating_sub(ColumnCount::ONE)
        .max(MIN_WRAP_COLS)
}

/// Narrows a moved block's first visual row so its jump label never covers code.
pub(super) fn cols_for(
    moved: Option<MovedRow>,
    cols: ColumnCount,
    label_cols: ColumnCount,
) -> ColumnCount {
    if moved.is_some_and(|moved| moved.starts_block) {
        cols.saturating_sub(label_cols).max(ColumnCount::ONE)
    } else {
        cols
    }
}
