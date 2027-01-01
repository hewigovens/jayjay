use jayjay_core::{DescriptionLayout, DescriptionPane};

#[uniffi::remote(Record)]
pub struct DescriptionPane {
    pub width: f32,
    pub height: f32,
    pub details_scale: f32,
    pub card_height: f32,
    pub character_width: f32,
    pub allows_panel: bool,
}

#[uniffi::remote(Record)]
pub struct DescriptionLayout {
    pub card_width: f32,
    pub column_gap: f32,
    pub card_beside_text: bool,
    pub body_height: f32,
    pub panel_limit: Option<f32>,
}

#[uniffi::export]
fn description_text_width_beside_card(pane: DescriptionPane) -> Option<f32> {
    pane.text_width_beside_card()
}

#[uniffi::export]
fn description_layout(
    pane: DescriptionPane,
    beside_height: Option<f32>,
    full_height: f32,
) -> DescriptionLayout {
    pane.layout(beside_height, full_height)
}
