use super::search::SettingsSearch;
use super::sidebar::sidebar;
use super::{
    SettingsSection, about, appearance, cli_diagnostics, config, data_privacy, diff, fonts,
    integrations, tools, workflow,
};

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, px, rgb, size,
};

use super::dropdown::{OpenDropdown, dropdown_overlay};

use super::font_catalog_state::FontCatalogState;
use crate::app::config::{AppConfigStore, current as current_cfg};
use crate::app::theme::{Theme, observe_window_appearance, ui_size};
use crate::ui::pane_drag::TrackPaneDrag;
use crate::ui::resizable_pane::ResizablePane;
use crate::ui::resize_handle::resize_handle;
use crate::ui::text_area::TextArea;
use jayjay_core::UserIdentity;
use jayjay_review::ReviewStoreSummary;

#[cfg(target_os = "macos")]
const CUSTOM_TERMINAL_EXAMPLE: &str = "Terminal";
#[cfg(not(target_os = "macos"))]
const CUSTOM_TERMINAL_EXAMPLE: &str = "foot --title JayJay";

pub struct SettingsView {
    pub(super) section: SettingsSection,
    focus_handle: FocusHandle,
    pub(super) scroll: ScrollHandle,
    pub(super) open_dropdown: Option<OpenDropdown>,
    pub(super) fonts: FontCatalogState,
    pub(super) jj_config: Option<config::JjConfigSnapshot>,
    pub(super) jj_config_loading: bool,
    pub(crate) identity: Option<UserIdentity>,
    pub(super) ai_tools: Option<tools::AiToolStatuses>,
    pub(super) cli_diagnostics: Option<cli_diagnostics::CliDiagnostics>,
    pub(super) forge_sign_in: Option<super::forges::ForgeSignIn>,
    pub(super) tools_loading: bool,
    /// `None` until the Integrations load lands; `Some(None)` when the CLI install surface is unavailable (no home directory).
    pub(super) cli_install: Option<Option<crate::app::cli_install::CliInstallState>>,
    pub(super) recently_copied: Option<SharedString>,
    pub(super) custom_editor_command: Entity<TextArea>,
    pub(super) custom_terminal_command: Entity<TextArea>,
    pub(super) edited_theme_dark: Option<bool>,
    pub(super) theme_grid_focus: FocusHandle,
    pub(super) review_summary: Option<ReviewStoreSummary>,
    pub(super) review_prompt: Option<data_privacy::ReviewDataPrompt>,
    pub(super) checking_prune: bool,
    pub(super) sidebar: ResizablePane,
    pub(super) search: SettingsSearch,
    pub(super) shortcuts: Entity<super::shortcuts::ShortcutSettings>,
    flock: Option<Entity<super::flock::FlockView>>,
}

impl SettingsView {
    pub fn open(cx: &mut App) {
        Self::open_window(None, cx);
    }

    pub fn open_section(section: SettingsSection, cx: &mut App) {
        Self::open_window(Some(section), cx);
    }

    fn open_window(section: Option<SettingsSection>, cx: &mut App) {
        if let Some(handle) = cx
            .windows()
            .into_iter()
            .find_map(|handle| handle.downcast::<Self>())
        {
            let _ = handle.update(cx, |view, window, cx| {
                window.activate_window();
                if let Some(section) = section {
                    view.select_section(section, window, cx);
                }
                view.search.focus(window, cx);
            });
            return;
        }
        let section = section.unwrap_or(SettingsSection::Appearance);
        let bounds = Bounds::centered(None, size(px(800.), px(560.)), cx);
        let window_handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(760.), px(500.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some(jayjay_i18n::settings::window_title().into()),
                        ..Default::default()
                    }),
                    ..crate::app::window_options()
                },
                |_, cx| {
                    cx.new(|cx| {
                        cx.observe_global::<AppConfigStore>(|_, cx| cx.notify())
                            .detach();
                        cx.observe_global::<Theme>(|_, cx| cx.notify()).detach();
                        let cfg = current_cfg(cx);
                        let custom_editor_command = tools::persisted_command(
                            cfg.tools.custom_editor_command.clone(),
                            jayjay_i18n::settings::example("code --reuse-window"),
                            |cfg, value| cfg.tools.custom_editor_command = value,
                            cx,
                        );
                        let custom_terminal_command = tools::persisted_command(
                            cfg.tools.custom_terminal_command.clone(),
                            jayjay_i18n::settings::example(CUSTOM_TERMINAL_EXAMPLE),
                            |cfg, value| cfg.tools.custom_terminal_command = value,
                            cx,
                        );
                        let mut view = Self {
                            shortcuts: cx.new(super::shortcuts::ShortcutSettings::new),
                            section,
                            focus_handle: cx.focus_handle(),
                            scroll: ScrollHandle::new(),
                            open_dropdown: None,
                            fonts: FontCatalogState::default(),
                            jj_config: None,
                            jj_config_loading: false,
                            identity: None,
                            ai_tools: None,
                            cli_diagnostics: None,
                            forge_sign_in: None,
                            tools_loading: false,
                            cli_install: None,
                            recently_copied: None,
                            custom_editor_command,
                            custom_terminal_command,
                            edited_theme_dark: None,
                            theme_grid_focus: cx.focus_handle().tab_stop(true),
                            review_summary: None,
                            review_prompt: None,
                            checking_prune: false,
                            sidebar: Self::sidebar_pane(cx),
                            search: SettingsSearch::new(cx),
                            flock: None,
                        };
                        view.load_section(section, cx);
                        view
                    })
                },
            )
            .ok();
        if let Some(handle) = window_handle {
            let _ = handle.update(cx, |view, window, cx| {
                observe_window_appearance(window, cx);
                view.search.focus(window, cx);
            });
        }
    }

    fn settings_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<SettingsView>,
        cfg: std::sync::Arc<crate::app::config::AppConfig>,
        t: &Theme,
        active: SettingsSection,
    ) -> gpui::Div {
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .debug_selector(|| "settings-page-title".to_owned())
                    .flex()
                    .flex_none()
                    .items_center()
                    .min_h(px(t.scaled_control_height(44., 14.)))
                    .px(ui_size(20.))
                    .text_size(ui_size(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(active.label()),
            )
            .child(if active == SettingsSection::KeyboardShortcuts {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px(ui_size(20.))
                    .pt(ui_size(8.))
                    .pb(ui_size(16.))
                    .child(self.section_body(&cfg, t, window, cx))
                    .into_any_element()
            } else {
                div()
                    .id("settings-scroll")
                    .debug_selector(|| "settings-scroll".to_owned())
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .scrollbar_width(px(0.))
                    .child(
                        div()
                            .w_full()
                            .px(ui_size(20.))
                            .pt(ui_size(8.))
                            .pb(ui_size(24.))
                            .child(self.section_body(&cfg, t, window, cx)),
                    )
                    .into_any_element()
            })
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = current_cfg(cx);
        let t = crate::app::theme::theme_for_window(window, cx).clone();
        let active = self.section;
        let dropdown = self.open_dropdown.clone();
        let sidebar_width = self.sidebar.fitted(f32::from(window.viewport_size().width));
        let flock = self
            .flock
            .clone()
            .filter(|_| active == SettingsSection::Flock);
        let gift = flock
            .as_ref()
            .and_then(|flock| flock.update(cx, |flock, cx| flock.gift(&t, cx)));

        let mut root = div()
            .font_family(crate::app::fonts::interface())
            .track_focus(&self.focus_handle)
            .key_context("SettingsView")
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let modifiers = &event.keystroke.modifiers;
                if this.section == SettingsSection::Flock
                    && event.keystroke.key == "tab"
                    && !(modifiers.platform || modifiers.alt || modifiers.control)
                    && let Some(flock) = this.flock.clone()
                {
                    let backward = event.keystroke.modifiers.shift;
                    flock.update(cx, |flock, cx| flock.handle_tab(backward, window, cx));
                    cx.stop_propagation();
                }
            }))
            .on_action(
                cx.listener(|_, _: &crate::app::actions::CloseWindow, window, _cx| {
                    window.remove_window();
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::app::actions::Dismiss, window, cx| {
                    if this.review_prompt.take().is_some() {
                        cx.notify();
                    } else if !(this.section == SettingsSection::Flock
                        && this
                            .flock
                            .as_ref()
                            .is_some_and(|flock| flock.update(cx, |flock, cx| flock.dismiss(cx))))
                        && !this.clear_search(window, cx)
                    {
                        window.remove_window();
                    }
                }),
            )
            .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if matches!(
                    this.section,
                    SettingsSection::KeyboardShortcuts | SettingsSection::Appearance
                ) && event.keystroke.key == "tab"
                    && !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.alt
                {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .relative()
            .flex()
            .flex_row()
            .size_full()
            .bg(rgb(t.detail_bg))
            .text_color(rgb(t.fg))
            .track_pane_drag(
                self.sidebar.is_dragging(),
                Self::drag_sidebar_to,
                Self::end_sidebar_drag,
                cx,
            )
            .child(sidebar(self, sidebar_width, &t, cx))
            .child(resize_handle(
                "settings-sidebar-resize-handle",
                &t,
                Self::start_sidebar_drag,
                cx,
            ))
            .child(
                self.settings_page(window, cx, cfg, &t, active)
                    .children(gift),
            );
        if let Some(d) = dropdown {
            root = root.child(dropdown_overlay(d, &t, window, cx));
        }
        if let Some(sheet) =
            flock.and_then(|flock| flock.update(cx, |flock, cx| flock.sheet(&t, window, cx)))
        {
            root = root.child(sheet);
        }
        if let Some(prompt) = &self.review_prompt {
            root = root.child(prompt.render(self.review_summary, &t, cx));
        }
        root
    }
}

impl SettingsView {
    pub(super) fn select_section(
        &mut self,
        section: SettingsSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.section == section {
            return;
        }
        self.shortcuts
            .update(cx, |shortcuts, cx| shortcuts.cancel(cx));
        if !self.search.is_focused(window, cx) {
            self.focus_handle.focus(window, cx);
        }
        self.section = section;
        self.open_dropdown = None;
        self.fonts.pending_dropdown = None;
        self.scroll.set_offset(Default::default());
        self.load_section(section, cx);
        cx.notify();
    }

    pub(super) fn load_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        match section {
            SettingsSection::Fonts => self.ensure_font_catalog_loaded(cx),
            SettingsSection::Integrations => self.ensure_tools_loaded(cx),
            SettingsSection::Jujutsu => self.ensure_jj_config_loaded(cx),
            SettingsSection::DataPrivacy => self.refresh_review_summary(cx),
            SettingsSection::Flock | SettingsSection::About => self.ensure_flock(cx),
            _ => {}
        }
    }

    pub(super) fn ensure_flock(&mut self, cx: &mut Context<Self>) {
        if self.flock.is_none() {
            let flock = cx.new(super::flock::FlockView::new);
            cx.observe(&flock, |_, _, cx| cx.notify()).detach();
            self.flock = Some(flock);
        }
    }

    fn section_body(
        &self,
        cfg: &crate::app::config::AppConfig,
        t: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.section {
            SettingsSection::Appearance => appearance::appearance_section(self, cfg, t, window, cx),
            SettingsSection::Fonts => fonts::fonts_section(cfg, t, window, cx),
            SettingsSection::KeyboardShortcuts => self.shortcuts.clone().into_any_element(),
            SettingsSection::Diff => diff::diff_section(cfg, t),
            SettingsSection::Workflow => workflow::workflow_section(cfg, t),
            SettingsSection::Integrations => integrations::integrations_section(self, cfg, t, cx),
            SettingsSection::Jujutsu => config::jujutsu_section(
                self.identity.as_ref(),
                self.jj_config.as_ref(),
                self.jj_config_loading,
                self.recently_copied.as_ref(),
                t,
                cx,
            ),
            SettingsSection::DataPrivacy => data_privacy::data_privacy_section(self, cfg, t, cx),
            SettingsSection::Flock => self
                .flock
                .as_ref()
                .expect("flock page initialized")
                .clone()
                .into_any_element(),
            SettingsSection::About => about::about_section(
                self.flock
                    .as_ref()
                    .expect("about page initialized")
                    .read(cx)
                    .icon(72., t, cx),
                t,
            )
            .into_any_element(),
        }
    }
}
