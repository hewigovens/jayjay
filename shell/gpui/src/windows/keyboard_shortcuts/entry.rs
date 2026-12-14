use crate::app::key_caps::KeyCaps;
use crate::app::theme::{Theme, ui_size};
use crate::ui::primitives::key_cap;
use gpui::{
    Action, AnyElement, App, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
};
use jayjay_core::shortcuts::{EffectiveBindings, ShortcutCommand};

pub(super) enum ShortcutEntry {
    Command(ShortcutCommand),
    Action {
        title: fn() -> String,
        action: fn() -> Box<dyn Action>,
    },
    Hint {
        title: fn() -> String,
        gesture: fn() -> String,
    },
}

impl ShortcutEntry {
    fn title(&self) -> String {
        match self {
            Self::Command(command) => command.title(),
            Self::Action { title, .. } | Self::Hint { title, .. } => title(),
        }
    }

    pub(super) fn is_visible(&self, bindings: &EffectiveBindings) -> bool {
        match self {
            Self::Command(command) => bindings.entry(*command).chords().next().is_some(),
            Self::Action { .. } | Self::Hint { .. } => true,
        }
    }

    fn key_caps(&self, bindings: &EffectiveBindings, cx: &App) -> Vec<String> {
        match self {
            Self::Command(command) => {
                let mut caps = Vec::new();
                for chord in bindings.entry(*command).chords() {
                    if !caps.is_empty() {
                        caps.push("/".to_owned());
                    }
                    caps.extend(chord.symbols(bindings.platform()));
                }
                caps
            }
            Self::Action { action, .. } => KeyCaps::for_action(action().as_ref(), cx)
                .map(|caps| caps.caps().to_vec())
                .unwrap_or_default(),
            Self::Hint { gesture, .. } => vec![gesture()],
        }
    }

    pub(super) fn render(
        &self,
        id: &str,
        bindings: &EffectiveBindings,
        t: &Theme,
        cx: &App,
    ) -> AnyElement {
        let label = self.title();
        let keys = self.key_caps(bindings, cx);
        let accessible_label = format!("{}: {}", label, keys.join(" "));
        let mut caps = div().flex().items_center().gap(ui_size(4.));
        for (ix, key) in keys.into_iter().enumerate() {
            let selector = format!("shortcut-key-{id}-{ix}-{key}");
            caps = caps.child(
                key_cap(key, t)
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector),
            );
        }
        let selector = format!("shortcut-entry-{id}");
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector)
            .role(gpui::Role::Label)
            .aria_label(accessible_label)
            .flex()
            .items_center()
            .justify_between()
            .gap(ui_size(12.))
            .text_size(ui_size(13.))
            .child(div().min_w_0().child(label))
            .child(caps)
            .into_any_element()
    }
}
