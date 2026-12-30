mod colors;
mod content_row;
mod gutter;
mod hunk_tag;
mod note_row;

pub use colors::{code_colors, line_bg_color};
pub use content_row::{
    CODE_INSET, conflict_stripe_overlay, content_row, link_underline, selection_overlay,
};
pub use gutter::{
    GutterWidths, REVIEW_STRIPE_WIDTH, content_row_tint, gutter_column, interactive_gutter_row,
    review_stripe, review_stripe_spacer,
};
pub use hunk_tag::tag_for_hunk_type;
pub use note_row::{note_content_row, note_dot_cell, note_gutter_row};

#[cfg(test)]
mod tests;
