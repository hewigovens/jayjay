use jayjay_i18n::diff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageDiffMode {
    SideBySide,
    Swipe,
    OnionSkin,
}

impl ImageDiffMode {
    pub const ALL: [Self; 3] = [Self::SideBySide, Self::Swipe, Self::OnionSkin];

    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|mode| mode.id() == id)
            .unwrap_or(Self::SideBySide)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::SideBySide => "side-by-side",
            Self::Swipe => "swipe",
            Self::OnionSkin => "onion-skin",
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::SideBySide => diff::side_by_side(),
            Self::Swipe => diff::image_swipe(),
            Self::OnionSkin => diff::image_onion_skin(),
        }
    }
}
