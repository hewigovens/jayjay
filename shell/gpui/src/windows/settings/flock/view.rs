use super::activation::Activation;
use super::artwork::Artwork;
use super::store_source::FlockStoreSource;
use crate::app::theme::{Theme, ui_size};
use crate::app::{config, links};
use crate::ui::icons::{self, glyph};
use crate::ui::{logo::Logo, text_area::TextArea};
use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, BoxShadow, Context, Div, Entity,
    Focusable, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, img,
    prelude::FluentBuilder as _, px, rgb,
};
use jayjay_core::flock::{FlockIcon, FlockMember};
use jayjay_core::theme::mix;
use jayjay_i18n::{common, settings};
use std::{rc::Rc, time::Duration};

const FEATHER_BG: u32 = 0xFAF2DE;
const FEATHER_FG: u32 = 0x1F3861;

pub(super) enum Sheet {
    Code,
    Activation(Activation),
}

pub(crate) struct FlockView {
    pub(super) member: Option<FlockMember>,
    pub(super) loaded: bool,
    pub(super) sheet: Option<Sheet>,
    pub(super) message: Option<String>,
    pub(super) busy: bool,
    pub(super) focus_code: bool,
    pub(super) code: Entity<TextArea>,
    pub(super) name: Entity<TextArea>,
    artwork: Artwork,
    logo: Logo,
    replay: usize,
}

impl FlockView {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| TextArea::new("", settings::flock_code_field(), false, 30., cx));
        let name = cx.new(|cx| TextArea::new("", settings::flock_code_name(), false, 30., cx));
        TextArea::subscribe_updates(&code, cx);
        TextArea::subscribe_updates(&name, cx);
        let store = FlockStoreSource::current(cx);
        cx.spawn(async move |this, cx| {
            let member = cx
                .background_spawn(async move { store.open().member() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.member = member;
                view.loaded = true;
                cx.notify();
            });
        })
        .detach();
        Self {
            member: None,
            loaded: false,
            sheet: None,
            message: None,
            busy: false,
            focus_code: false,
            code,
            name,
            artwork: Artwork::load(cx),
            logo: Logo::load(cx),
            replay: 0,
        }
    }

    fn active_icon(&self, cx: &App) -> FlockIcon {
        if self.member.is_some() {
            FlockIcon::from_id(&config::current(cx).flock_icon)
        } else {
            FlockIcon::Classic
        }
    }

    pub(crate) fn icon(&self, size: f32, t: &Theme, cx: &App) -> AnyElement {
        let icon = self.active_icon(cx);
        div()
            .debug_selector(move || format!("flock-active-{}", icon.id()))
            .child(self.bird(icon, size, t))
            .into_any_element()
    }

    fn bird(&self, icon: FlockIcon, size: f32, t: &Theme) -> AnyElement {
        self.artwork
            .bird(icon, t.is_dark, size)
            .unwrap_or_else(|| self.logo.app_icon(size, t))
    }

    pub(super) fn code_ready(&self, cx: &App) -> bool {
        !self.code.read(cx).text().trim().is_empty() && !self.name.read(cx).text().trim().is_empty()
    }

    pub(super) fn open_code(&mut self, cx: &mut Context<Self>) {
        if self.sheet.is_some() {
            return;
        }
        self.sheet = Some(Sheet::Code);
        self.focus_code = true;
        self.message = None;
        cx.notify();
    }

    pub(super) fn close_sheet(&mut self, cx: &mut Context<Self>) {
        if matches!(self.sheet, Some(Sheet::Code)) {
            self.message = None;
            self.code.update(cx, |field, cx| field.clear(cx));
            self.name.update(cx, |field, cx| field.clear(cx));
        }
        self.sheet = None;
        cx.notify();
    }

    pub(crate) fn dismiss(&mut self, cx: &mut Context<Self>) -> bool {
        if self.sheet.is_none() || self.busy {
            return self.busy;
        }
        self.close_sheet(cx);
        true
    }

    pub(crate) fn handle_tab(&self, backward: bool, window: &mut Window, cx: &mut App) {
        if matches!(self.sheet, Some(Sheet::Code)) {
            let next = if self.code.focus_handle(cx).is_focused(window) {
                &self.name
            } else {
                &self.code
            };
            window.focus(&next.focus_handle(cx), cx);
        } else if backward {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
    }

    pub(super) fn action(
        control: Stateful<Div>,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let action = Rc::new(action);
        let click = action.clone();
        control
            .tab_index(0)
            .role(Role::Button)
            .on_click(cx.listener(move |view, _, _, cx| click(view, cx)))
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    action(view, cx);
                }
            }))
    }

    fn header(&self, t: &Theme, cx: &Context<Self>) -> Div {
        let mut header = div()
            .flex()
            .flex_col()
            .gap(ui_size(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(ui_size(8.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(ui_size(24.))
                            .font_weight(FontWeight::BOLD)
                            .child(settings::flock_title()),
                    )
                    .child(Self::action(
                        link("flock-forget", settings::flock_forget(), t.fg_dim)
                            .debug_selector(|| "flock-forget".to_owned()),
                        cx,
                        |view, cx| view.forget(cx),
                    )),
            )
            .child(dim(settings::flock_thanks(), 12., t));
        if self.sheet.is_none()
            && let Some(message) = &self.message
        {
            header = header.child(error(message.clone(), t));
        }
        header
    }

    fn feather(&self, member: &FlockMember, cx: &mut Context<Self>) -> AnyElement {
        let name = member
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&member.login)
            .to_owned();
        let card = div()
            .id("flock-feather")
            .aria_label(name.clone())
            .aria_description(settings::flock_replay())
            .debug_selector(|| "flock-feather".to_owned())
            .flex()
            .flex_col()
            .items_center()
            .gap(ui_size(8.))
            .p(ui_size(20.))
            .w(ui_size(230.))
            .max_w_full()
            .rounded_lg()
            .bg(rgb(FEATHER_BG))
            .text_color(rgb(FEATHER_FG))
            .shadow_md()
            .child(
                div()
                    .text_size(ui_size(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(settings::flock_title()),
            )
            .child(img(self.artwork.feather.clone()).size(ui_size(130.)))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(ui_size(19.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_center()
                    .line_clamp(2)
                    .child(name),
            )
            .child(
                div()
                    .text_size(ui_size(9.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(settings::flock_feather_title()),
            );
        Self::action(card.cursor_pointer(), cx, |view, cx| {
            view.replay += 1;
            cx.notify();
        })
        .with_animation(
            ("flock-replay", self.replay),
            Animation::new(Duration::from_millis(650)),
            |card, delta| card.opacity(1. - 0.2 * (delta * std::f32::consts::PI).sin()),
        )
        .into_any_element()
    }

    fn picker(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let active = self.active_icon(cx);
        let tiles = FlockIcon::ALL.into_iter().map(|icon| {
            let bird = icon.id();
            let selected = icon == active;
            let tile =
                div()
                    .id(SharedString::from(format!("flock-icon-{bird}")))
                    .debug_selector(move || format!("flock-icon-{bird}"))
                    .aria_label(icon.title())
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(ui_size(6.))
                    .w(ui_size(88.))
                    .p(ui_size(6.))
                    .rounded_lg()
                    .when(selected, |tile| tile.bg(rgb(t.selected_bg)))
                    .child(div().relative().child(self.bird(icon, 72., t)).when(
                        selected,
                        |image| {
                            image.child(
                                div()
                                    .absolute()
                                    .top(ui_size(-2.))
                                    .right(ui_size(-2.))
                                    .child(icons::icon(glyph::CHECK, 14., t.selected_accent)),
                            )
                        },
                    ))
                    .child(
                        div()
                            .text_size(ui_size(11.))
                            .text_center()
                            .child(icon.title()),
                    );
            Self::action(tile.cursor_pointer(), cx, move |_, cx| {
                config::update(cx, |cfg| cfg.flock_icon = bird.to_owned());
                cx.notify();
            })
        });
        div()
            .flex()
            .flex_col()
            .gap(ui_size(12.))
            .w_full()
            .p(ui_size(16.))
            .rounded_lg()
            .bg(rgb(t.row_alt_bg))
            .child(
                div()
                    .text_size(ui_size(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(settings::flock_about_icon()),
            )
            .child(div().flex().flex_wrap().gap(ui_size(12.)).children(tiles))
            .child(dim(settings::flock_about_detail(), 11., t))
    }

    fn locked_preview(&self, t: &Theme) -> Div {
        let ink = mix(t.detail_bg, t.fg, 0.25);
        let feather = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(ui_size(8.))
            .p(ui_size(20.))
            .w(ui_size(230.))
            .max_w_full()
            .rounded_lg()
            .bg(rgb(FEATHER_BG))
            .shadow_md()
            .child(blob(FEATHER_FG, 90., 12., t))
            .child(blob(Artwork::FEATHER_TINT, 130., 130., t))
            .child(blob(FEATHER_FG, 150., 22., t))
            .child(blob(FEATHER_FG, 70., 10., t));
        let tiles = FlockIcon::ALL.into_iter().map(|icon| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(ui_size(6.))
                .w(ui_size(88.))
                .p(ui_size(6.))
                .child(blob(Artwork::tint(icon), 72., 72., t))
                .child(blob(ink, 56., 10., t))
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(ui_size(20.))
            .child(div().w_full().child(blob(ink, 180., 28., t)))
            .child(feather)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(ui_size(12.))
                    .w_full()
                    .p(ui_size(16.))
                    .rounded_lg()
                    .bg(rgb(t.row_alt_bg))
                    .child(blob(ink, 90., 14., t))
                    .child(div().flex().flex_wrap().gap(ui_size(12.)).children(tiles))
                    .child(blob(ink, 200., 10., t)),
            )
    }
}

impl Render for FlockView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::app::theme::theme_for_window(window, cx).clone();
        let page = div()
            .debug_selector(|| "settings-flock".to_owned())
            .text_size(ui_size(12.));
        if !self.loaded {
            return page.child(common::checking());
        }
        let Some(member) = &self.member else {
            return page.child(self.locked_preview(&t).opacity(0.6));
        };
        page.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(ui_size(20.))
                .child(self.header(&t, cx).w_full())
                .child(self.feather(member, cx))
                .child(dim(settings::flock_keep(), 11., &t))
                .child(self.picker(&t, cx)),
        )
    }
}

pub(super) fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    t: &Theme,
    primary: bool,
) -> Stateful<Div> {
    let label = label.into();
    crate::ui::primitives::button(id, label.clone(), t, primary).aria_label(label)
}

pub(super) fn small_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    t: &Theme,
) -> Stateful<Div> {
    let label = label.into();
    crate::ui::primitives::small_button(id, label.clone(), t).aria_label(label)
}

pub(super) fn link(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    color: u32,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id.into())
        .aria_label(label.clone())
        .text_size(ui_size(11.))
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(|s| s.underline())
        .child(label)
}

pub(super) fn sponsor_link(t: &Theme, cx: &Context<FlockView>) -> Stateful<Div> {
    FlockView::action(
        link(
            "flock-sponsor",
            settings::flock_sponsor(),
            t.selected_accent,
        )
        .self_start(),
        cx,
        |_, cx| links::open_url(cx, links::SPONSOR_URL),
    )
}

fn blob(color: u32, width: f32, height: f32, t: &Theme) -> Div {
    let (width, height) = (t.scaled_font_size(width), t.scaled_font_size(height));
    let blur = width.min(height) * 0.35;
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(width))
        .h(px(height))
        .child(
            div()
                .w(px(width - blur * 2.))
                .h(px(height - blur * 2.))
                .rounded_full()
                .shadow(vec![
                    BoxShadow::new(px(0.), px(0.), rgb(color).into())
                        .blur_radius(px(blur))
                        .spread_radius(px(blur * 0.5)),
                ]),
        )
}

pub(super) fn dim(text: impl Into<SharedString>, size: f32, t: &Theme) -> Div {
    div()
        .text_size(ui_size(size))
        .text_color(rgb(t.fg_dim))
        .whitespace_normal()
        .child(text.into())
}

pub(super) fn error(text: String, t: &Theme) -> Div {
    div()
        .debug_selector(|| "flock-error".to_owned())
        .text_size(ui_size(11.))
        .text_color(rgb(t.error_fg))
        .whitespace_normal()
        .child(text)
}
