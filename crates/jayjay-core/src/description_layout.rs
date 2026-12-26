/// A 40-character commit ID with its icon and copy button.
const CARD_WIDTH: f32 = 340.;
const COLUMN_GAP: f32 = 24.;
/// Room for a line hard-wrapped as Git suggests.
const MINIMUM_COLUMNS: f32 = 72.;
const MINIMUM_BODY_HEIGHT: f32 = 160.;

/// What a shell measured before it lays out an expanded description, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DescriptionPane {
    /// Between the pane's insets.
    pub width: f32,
    pub height: f32,
    pub details_scale: f32,
    /// Without the diff actions, which may end below the text.
    pub card_height: f32,
    /// The average width of a character in the body's font.
    pub character_width: f32,
    /// A mode that needs the diff keeps even the longest text in the header.
    pub allows_panel: bool,
}

/// How an expanded description shares the pane with its details card and the diff.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DescriptionLayout {
    pub card_width: f32,
    pub column_gap: f32,
    /// Otherwise the details are plain rows under the text.
    pub card_beside_text: bool,
    /// The most the text may take before it scrolls.
    pub body_height: f32,
    /// Set for text too long for the header, which opens in a panel over the diff: the most its title, text and details may take together.
    pub panel_limit: Option<f32>,
}

impl DescriptionPane {
    /// The strip of diff that stays in sight under a panel.
    pub const PANEL_MARGIN: f32 = 24.;

    /// The width text gets beside the card, unless the pane is too narrow for both.
    pub fn text_width_beside_card(&self) -> Option<f32> {
        let width = self.width - self.card_width() - self.column_gap();
        (width >= self.character_width * MINIMUM_COLUMNS).then_some(width)
    }

    /// `beside_height` is the text's height at `text_width_beside_card`, `full_height` its height across the pane.
    pub fn layout(&self, beside_height: Option<f32>, full_height: f32) -> DescriptionLayout {
        // A card taller than its text would leave a hole under the text.
        let beside_height = beside_height.filter(|height| *height >= self.card_height);
        let header_height = (self.height * 0.4).max(MINIMUM_BODY_HEIGHT);
        let in_panel = self.allows_panel && beside_height.unwrap_or(full_height) > header_height;
        DescriptionLayout {
            card_width: self.card_width(),
            column_gap: self.column_gap(),
            card_beside_text: beside_height.is_some(),
            body_height: if in_panel {
                header_height.max(self.height * 0.6)
            } else {
                header_height
            },
            panel_limit: in_panel.then_some(self.height - Self::PANEL_MARGIN),
        }
    }

    fn card_width(&self) -> f32 {
        CARD_WIDTH * self.details_scale
    }

    fn column_gap(&self) -> f32 {
        COLUMN_GAP * self.details_scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANE: DescriptionPane = DescriptionPane {
        width: 864.,
        height: 1000.,
        details_scale: 1.,
        card_height: 100.,
        character_width: 6.25,
        allows_panel: true,
    };

    #[test]
    fn the_card_needs_room_for_a_wrapped_line_beside_it() {
        assert_eq!(PANE.text_width_beside_card(), Some(500.));
        let narrow = DescriptionPane {
            width: 813.,
            ..PANE
        };
        assert_eq!(narrow.text_width_beside_card(), None);
        let large_text = DescriptionPane {
            details_scale: 1.5,
            ..PANE
        };
        assert_eq!(large_text.text_width_beside_card(), None);
    }

    #[test]
    fn the_card_stands_beside_text_at_least_as_tall() {
        assert!(PANE.layout(Some(100.), 60.).card_beside_text);
        assert!(!PANE.layout(Some(99.), 60.).card_beside_text);
        assert!(!PANE.layout(None, 900.).card_beside_text);
    }

    #[test]
    fn text_opens_in_a_panel_once_it_overflows_at_the_width_it_gets() {
        let panel = PANE.layout(Some(401.), 250.);
        assert_eq!((panel.body_height, panel.panel_limit), (600., Some(976.)));

        let fits = PANE.layout(Some(400.), 250.);
        assert_eq!((fits.body_height, fits.panel_limit), (400., None));

        // The card is taller than the text beside it, so the text gets the full width and fits.
        let tall_card = DescriptionPane {
            card_height: 500.,
            ..PANE
        };
        assert_eq!(tall_card.layout(Some(401.), 250.).panel_limit, None);
    }

    #[test]
    fn text_stays_in_the_header_without_a_panel() {
        let header_only = DescriptionPane {
            allows_panel: false,
            ..PANE
        };
        let layout = header_only.layout(Some(900.), 700.);
        assert_eq!((layout.body_height, layout.panel_limit), (400., None));
    }

    #[test]
    fn a_short_pane_still_shows_a_readable_part_of_the_text() {
        let short = DescriptionPane {
            height: 200.,
            ..PANE
        };
        assert_eq!(short.layout(None, 100.).body_height, 160.);
        assert_eq!(short.layout(None, 900.).body_height, 160.);
    }
}
