use gpui::Window;
use jayjay_core::DescriptionLayout;

use super::description_layout::Measurement;

#[derive(Default)]
pub(crate) struct DescriptionState {
    pub revision: Option<String>,
    pub expanded: bool,
    auto_expand: bool,
    /// Whether the last frame drew the description in a panel, which Escape closes.
    pub in_panel: bool,
    pub panel_blocked: bool,
    measured: Option<(Measurement, DescriptionLayout)>,
}

impl DescriptionState {
    pub fn sync_selection(&mut self, revision: Option<String>, auto_expand: bool) {
        if self.revision != revision {
            *self = Self {
                revision,
                expanded: auto_expand,
                auto_expand,
                ..Self::default()
            };
        }
    }

    pub(super) fn layout(
        &mut self,
        input: Measurement,
        input_active: bool,
        window: &Window,
    ) -> Option<DescriptionLayout> {
        let layout = match &self.measured {
            Some((previous, layout)) if previous == &input => *layout,
            _ => {
                let layout = input.layout(window);
                self.measured = Some((input, layout));
                layout
            }
        };
        self.panel_blocked = input_active && layout.panel_limit.is_some();
        self.in_panel = self.expanded && layout.panel_limit.is_some() && !input_active;
        (self.expanded && !self.panel_blocked).then_some(layout)
    }

    pub fn apply_preference(&mut self, auto_expand: bool) {
        if self.auto_expand == auto_expand {
            return;
        }
        self.auto_expand = auto_expand;
        self.expanded = auto_expand;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::theme::Theme;

    #[gpui::test]
    fn active_input_suspends_only_the_panel_and_a_rewrite_remeasures_it(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.add_empty_window().update(|window, cx| {
            let mut state = DescriptionState::default();
            state.sync_selection(Some("a".into()), true);
            let t = Theme::light();
            let change = jayjay_core::mock::change_info("a", "b");
            let measure = |body: &str| {
                Measurement::new(
                    &change,
                    body.to_owned().into(),
                    (400., 600.),
                    &t,
                    window,
                    cx,
                )
            };
            let long = "line\n".repeat(50);
            assert!(state.layout(measure(&long), true, window).is_none());
            assert!(
                state
                    .layout(measure(&long), false, window)
                    .unwrap()
                    .panel_limit
                    .is_some()
            );
            assert!(
                !state
                    .layout(measure("short"), true, window)
                    .unwrap()
                    .panel_limit
                    .is_some()
            );
        });
    }

    #[test]
    fn new_selection_uses_the_auto_expand_preference() {
        let mut state = DescriptionState::default();
        state.sync_selection(Some("a".into()), true);
        assert!(state.expanded);

        state.expanded = false;
        state.sync_selection(Some("a".into()), true);
        assert!(
            !state.expanded,
            "the same selection must keep a manual collapse"
        );

        state.sync_selection(Some("b".into()), true);
        assert!(state.expanded);
    }

    #[test]
    fn preference_changes_apply_to_the_current_description() {
        let mut state = DescriptionState::default();
        state.sync_selection(Some("a".into()), false);
        assert!(!state.expanded);

        state.apply_preference(true);
        assert!(state.expanded);
        state.expanded = false;
        state.apply_preference(true);
        assert!(
            !state.expanded,
            "an unchanged preference must not override a manual collapse"
        );

        state.apply_preference(false);
        assert!(!state.expanded);
    }
}
