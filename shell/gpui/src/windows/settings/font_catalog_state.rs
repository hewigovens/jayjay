use gpui::{Pixels, Point};

use super::dropdown_field::DropdownField;
use crate::app::fonts::FontCatalog;

#[derive(Default)]
pub(super) struct FontCatalogState {
    pub catalog: Option<FontCatalog>,
    pub loading: bool,
    pub pending_dropdown: Option<(DropdownField, Point<Pixels>)>,
}
