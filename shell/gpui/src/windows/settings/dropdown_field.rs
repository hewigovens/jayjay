use gpui::{AnyElement, Context, MouseDownEvent, Pixels, Point, SharedString, Window};

use super::SettingsView;
use crate::app::config::{self, AppConfig};
use crate::app::fonts::{self, FontCatalog};
use crate::app::theme::Theme;
use crate::app::tools::{EDITOR_OPTIONS, TERMINAL_OPTIONS};
use crate::ui::dropdown::{DropdownMenu, DropdownOption, dropdown_button};
use jayjay_i18n::settings;

const SYSTEM_LANGUAGE: &str = "system";

/// A setting chosen from a dropdown menu.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DropdownField {
    Editor,
    Terminal,
    InterfaceFont,
    CodeFont,
    Language,
}

impl DropdownField {
    fn id(self) -> &'static str {
        match self {
            Self::Editor => "editor",
            Self::Terminal => "terminal",
            Self::InterfaceFont => "interface-font-family",
            Self::CodeFont => "code-font-family",
            Self::Language => "language",
        }
    }

    fn label(self, cfg: &AppConfig) -> String {
        match self {
            Self::Editor => static_label(EDITOR_OPTIONS, &cfg.tools.external_editor),
            Self::Terminal => static_label(TERMINAL_OPTIONS, &cfg.tools.terminal),
            Self::InterfaceFont => fonts::interface_preference_label(&cfg.interface_font_family),
            Self::CodeFont => fonts::mono_preference_label(&cfg.code_font_family),
            Self::Language => cfg
                .language
                .as_deref()
                .and_then(|tag| jayjay_i18n::Language::all().find(|language| language.tag == tag))
                .map_or_else(settings::language_system, |language| {
                    language.name.to_owned()
                }),
        }
    }

    /// The options, or `None` while a font field still waits for the catalog.
    fn options(self, fonts: Option<&FontCatalog>) -> Option<Vec<DropdownOption>> {
        Some(match self {
            Self::Editor => static_options(EDITOR_OPTIONS),
            Self::Terminal => static_options(TERMINAL_OPTIONS),
            Self::InterfaceFont => font_options(
                fonts::interface_preference_label(""),
                [(settings::my_fonts(), fonts?.interface.clone())],
            ),
            Self::CodeFont => {
                let code = &fonts?.code;
                font_options(
                    fonts::mono_preference_label(""),
                    [
                        (settings::coding_fonts(), code.coding.clone()),
                        (settings::other_monospaced(), code.other.clone()),
                    ],
                )
            }
            Self::Language => language_options(),
        })
    }

    fn selected(self, cfg: &AppConfig) -> String {
        match self {
            Self::Editor => cfg.tools.external_editor.clone(),
            Self::Terminal => cfg.tools.terminal.clone(),
            Self::InterfaceFont if cfg.interface_font_family.is_empty() => {
                fonts::SYSTEM_PREFERENCE.to_owned()
            }
            Self::InterfaceFont => cfg.interface_font_family.clone(),
            Self::CodeFont => fonts::mono_preference_id(&cfg.code_font_family),
            Self::Language => cfg
                .language
                .clone()
                .unwrap_or_else(|| SYSTEM_LANGUAGE.to_owned()),
        }
    }

    fn select(self, value: String, cfg: &mut AppConfig) {
        match self {
            Self::Editor => cfg.tools.external_editor = value,
            Self::Terminal => cfg.tools.terminal = value,
            Self::InterfaceFont if value == fonts::SYSTEM_PREFERENCE => {
                cfg.interface_font_family.clear();
            }
            Self::InterfaceFont => cfg.interface_font_family = value,
            Self::CodeFont => cfg.code_font_family = value,
            Self::Language => cfg.language = (value != SYSTEM_LANGUAGE).then_some(value),
        }
    }

    pub(super) fn button(
        self,
        cfg: &AppConfig,
        t: &Theme,
        cx: &mut Context<SettingsView>,
    ) -> AnyElement {
        dropdown_button(
            self.id(),
            self.label(cfg),
            t,
            cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                view.open_dropdown(self, event.position, cx);
            }),
        )
    }
}

fn language_options() -> Vec<DropdownOption> {
    let system = DropdownOption {
        id: SYSTEM_LANGUAGE.to_owned(),
        label: settings::language_system(),
        group: None,
    };
    let languages = jayjay_i18n::Language::all().map(|language| DropdownOption {
        id: language.tag.to_owned(),
        label: language.name.to_owned(),
        group: None,
    });
    std::iter::once(system).chain(languages).collect()
}

fn font_options<const N: usize>(
    system_label: String,
    groups: [(String, Vec<String>); N],
) -> Vec<DropdownOption> {
    let system = DropdownOption {
        id: fonts::SYSTEM_PREFERENCE.to_owned(),
        label: system_label,
        group: None,
    };
    let grouped = groups.into_iter().flat_map(|(group, families)| {
        let group = SharedString::from(group);
        families.into_iter().map(move |family| DropdownOption {
            id: family.clone(),
            label: family,
            group: Some(group.clone()),
        })
    });
    std::iter::once(system).chain(grouped).collect()
}

fn static_options(options: &[(&str, &str)]) -> Vec<DropdownOption> {
    options
        .iter()
        .map(|(id, label)| DropdownOption {
            id: (*id).to_owned(),
            label: (*label).to_owned(),
            group: None,
        })
        .collect()
}

fn static_label(options: &[(&str, &str)], current: &str) -> String {
    options
        .iter()
        .find(|(id, _)| *id == current)
        .map_or(current, |(_, label)| label)
        .to_owned()
}

impl SettingsView {
    pub(super) fn open_dropdown(
        &mut self,
        field: DropdownField,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(options) = field.options(self.fonts.catalog.as_ref()) else {
            self.fonts.pending_dropdown = Some((field, anchor));
            self.ensure_font_catalog_loaded(cx);
            return;
        };
        self.fonts.pending_dropdown = None;
        let menu = DropdownMenu {
            id: field.id(),
            anchor,
            options,
        };
        self.open_dropdown = Some((field, menu));
        cx.notify();
    }

    pub(super) fn close_dropdown(&mut self, cx: &mut Context<Self>) {
        self.fonts.pending_dropdown = None;
        if self.open_dropdown.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn dropdown_menu(
        &self,
        cfg: &AppConfig,
        t: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (field, menu) = self.open_dropdown.clone()?;
        Some(menu.render(
            &field.selected(cfg),
            t,
            window,
            cx.listener(|view, _, _, cx| view.close_dropdown(cx)),
            cx.listener(move |view, value: &String, _, cx| {
                config::update(cx, |cfg| field.select(value.clone(), cfg));
                view.close_dropdown(cx);
            }),
        ))
    }
}
