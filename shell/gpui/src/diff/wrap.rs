//! GPUI-shell glue around the shared wrap helpers in `jayjay_core::diff::wrap`.

use gpui::{Bounds, Pixels};

use jayjay_core::diff::{ColumnCount, DEFAULT_WRAP_COLS, wrap_cols_for_width};

use super::line::CODE_INSET;
pub use jayjay_core::diff::{sbs_line_to_row, visual_index_for_line, visual_index_for_sbs_row};

pub fn wrap_cols_from_bounds(bounds: Option<Bounds<Pixels>>, advance: Pixels) -> ColumnCount {
    let Some(bounds) = bounds else {
        return DEFAULT_WRAP_COLS;
    };
    wrap_cols_for_width(
        f32::from(bounds.size.width) - CODE_INSET,
        f32::from(advance),
    )
}
