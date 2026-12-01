use super::activation::Activation;
use crate::app::links;
use crate::app::theme::{Theme, ui_size};
use crate::ui::icons::{self, glyph};
use crate::ui::overlay::{overlay_actions, overlay_card, overlay_layer};
use crate::ui::text_area::TextArea;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, SharedString, Stateful, Styled,
    Window, div, rgb,
};
use jayjay_core::theme::mix;
use jayjay_i18n::{common, settings};

use super::view::{FlockView, Sheet, button, dim, error, link, small_button, sponsor_link};

impl FlockView {
    pub(crate) fn gift(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.loaded || self.member.is_some() {
            return None;
        }
        let code = button("flock-code", settings::flock_code_enter(), t, true)
            .debug_selector(|| "flock-code".to_owned());
        let verify = link("flock-verify", settings::flock_unlock(), t.selected_accent);
        // Controls behind an open sheet must not take keyboard focus.
        let (code, verify) = if self.sheet.is_none() {
            (
                Self::action(code, cx, |view, cx| view.open_code(cx)),
                Self::action(verify, cx, |view, cx| view.open_activation(cx)),
            )
        } else {
            (code, verify)
        };
        let overlay = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .items_center()
            .justify_center()
            .p(ui_size(24.))
            .child(
                div()
                    .debug_selector(|| "flock-gift".to_owned())
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(ui_size(12.))
                    .w(ui_size(360.))
                    .max_w_full()
                    .p(ui_size(24.))
                    .rounded(ui_size(16.))
                    .border_1()
                    .border_color(rgb(t.border))
                    .bg(rgb(mix(t.detail_bg, t.fg, 0.1)))
                    .shadow_lg()
                    .text_center()
                    .child(icons::icon(glyph::GIFT, 24., t.selected_accent))
                    .child(
                        div()
                            .text_size(ui_size(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(settings::flock_claim()),
                    )
                    .child(dim(settings::flock_gift_detail(), 12., t))
                    .child(code)
                    .child(verify),
            );
        Some(overlay.into_any_element())
    }

    pub(crate) fn sheet(
        &mut self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if std::mem::take(&mut self.focus_code) {
            window.focus(&self.code.focus_handle(cx), cx);
        }
        let card = match self.sheet.as_ref()? {
            Sheet::Code => self.code_sheet(t, cx),
            Sheet::Activation(activation) => self.activation_sheet(activation, t, cx),
        };
        Some(overlay_layer().child(card).into_any_element())
    }

    fn code_sheet(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let unlock = button("flock-redeem", settings::flock_code_unlock(), t, true)
            .debug_selector(|| "flock-redeem".to_owned());
        let unlock = if self.code_ready(cx) && !self.busy {
            Self::action(unlock, cx, |view, cx| view.redeem(cx))
        } else {
            unlock.opacity(0.45).cursor_default()
        };
        let mut card = sheet_card(settings::flock_code_title(), t)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    cx.stop_propagation();
                    view.redeem(cx);
                }
            }))
            .child(dim(settings::flock_code_detail(), 12., t))
            .child(field("flock-code-input", &self.code, cx))
            .child(field("flock-name-input", &self.name, cx));
        if let Some(message) = &self.message {
            card = card.child(error(message.clone(), t));
        }
        card.child(sponsor_link(t, cx)).child(overlay_actions(
            Self::action(
                button("flock-code-cancel", common::cancel(), t, false)
                    .debug_selector(|| "flock-code-cancel".to_owned()),
                cx,
                |view, cx| {
                    if !view.busy {
                        view.close_sheet(cx);
                    }
                },
            ),
            unlock,
        ))
    }

    fn activation_sheet(&self, activation: &Activation, t: &Theme, cx: &mut Context<Self>) -> Div {
        let mut card = sheet_card(settings::flock_claim(), t)
            .child(dim(settings::flock_gift_detail(), 12., t))
            .child(dim(settings::flock_privacy_detail(), 11., t));
        if let Some((code, _)) = &activation.sign_in {
            card = card.child(
                div()
                    .text_size(ui_size(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .font_family(crate::app::fonts::mono())
                    .child(code.clone()),
            );
        }
        if activation.busy {
            card = card.child(dim(
                if activation.sign_in.is_some() {
                    settings::waiting_for_approval()
                } else {
                    settings::flock_checking()
                },
                11.,
                t,
            ));
        }
        if let Some(message) = &activation.message {
            card = card.child(div().whitespace_normal().child(message.clone()));
        }
        if let Some(message) = &activation.error {
            card = card.child(error(message.clone(), t));
        }
        if !activation.busy {
            card = card
                .child(Self::action(
                    small_button("flock-other-account", settings::flock_another_account(), t)
                        .self_start(),
                    cx,
                    |view, cx| view.verify(true, cx),
                ))
                .child(sponsor_link(t, cx));
        }
        let confirm = match &activation.sign_in {
            Some((code, uri)) => {
                let (code, uri) = (code.clone(), uri.clone());
                Self::action(
                    button("flock-open", settings::copy_code_and_open(), t, true),
                    cx,
                    move |_, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                        links::open_url(cx, &uri);
                    },
                )
            }
            None => {
                let verify = button("flock-verify-confirm", settings::flock_verify(), t, true);
                if activation.busy {
                    verify.opacity(0.45).cursor_default()
                } else {
                    Self::action(verify, cx, |view, cx| view.verify(false, cx))
                }
            }
        };
        card.child(overlay_actions(
            Self::action(
                button("flock-cancel", common::cancel(), t, false),
                cx,
                |view, cx| view.close_sheet(cx),
            ),
            confirm,
        ))
    }
}
fn sheet_card(title: impl Into<SharedString>, t: &Theme) -> Div {
    overlay_card(t, 420.)
        .text_size(ui_size(12.))
        .text_color(rgb(t.fg))
        .child(
            div()
                .text_size(ui_size(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.fg))
                .child(title.into()),
        )
}

fn field(selector: &'static str, input: &Entity<TextArea>, cx: &App) -> Stateful<Div> {
    div()
        .id(selector)
        .track_focus(&input.focus_handle(cx))
        .debug_selector(move || selector.to_owned())
        .child(input.clone())
}
