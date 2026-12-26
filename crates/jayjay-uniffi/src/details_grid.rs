use jayjay_core::{DetailsCell, DetailsGrid, DetailsPosition};

#[uniffi::remote(Record)]
pub struct DetailsCell {
    pub width: f32,
    pub starts_line: bool,
    pub can_shorten: bool,
}

#[uniffi::remote(Record)]
pub struct DetailsPosition {
    pub line: u32,
    pub column: u32,
}

#[uniffi::remote(Record)]
pub struct DetailsGrid {
    pub positions: Vec<DetailsPosition>,
    pub column_widths: Vec<f32>,
    pub column_gap: f32,
    pub actions_beside: bool,
}

#[uniffi::export]
fn details_grid(
    cells: Vec<DetailsCell>,
    width: f32,
    actions_width: f32,
    scale: f32,
) -> DetailsGrid {
    DetailsGrid::new(&cells, width, actions_width, scale)
}
