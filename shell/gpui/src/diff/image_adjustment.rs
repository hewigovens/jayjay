use gpui::{
    AccessibleAction, App, CursorStyle, DispatchPhase, Entity, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, px, relative, rgb,
};

use crate::app::theme::Theme;
use crate::ui::primitives::HelpTag;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AdjustmentKind {
    Split,
    Swipe,
    Opacity,
}

impl AdjustmentKind {
    fn selector(self) -> &'static str {
        match self {
            Self::Split => "image-comparison-divider",
            Self::Swipe => "image-swipe-handle",
            Self::Opacity => "image-opacity-slider",
        }
    }

    fn limits(self) -> (f32, f32) {
        match self {
            Self::Split => (0.1, 0.9),
            Self::Swipe | Self::Opacity => (0., 1.),
        }
    }
}

pub(super) struct ImageAdjustment {
    focus: gpui::FocusHandle,
    kind: AdjustmentKind,
    pub(super) fraction: f32,
    drag_start: Option<(Point<Pixels>, f32)>,
    dragged: bool,
}

impl ImageAdjustment {
    const STEP: f32 = 0.05;

    pub(super) fn width(theme: &Theme) -> f32 {
        theme.scaled_font_size(12.)
    }

    pub(super) fn state(
        path: &str,
        kind: AdjustmentKind,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        window.use_keyed_state(
            SharedString::from(format!("image-diff-{}-{path}", kind.selector())),
            cx,
            |_, cx| Self {
                focus: cx.focus_handle().tab_stop(true),
                kind,
                fraction: 0.5,
                drag_start: None,
                dragged: false,
            },
        )
    }

    pub(super) fn handle(state: &Entity<Self>, theme: &Theme, cx: &App) -> impl IntoElement {
        let fraction = state.read(cx).fraction;
        let divider_width = Self::width(theme);
        let kind = state.read(cx).kind;
        let (min, max) = kind.limits();
        let mark = match kind {
            AdjustmentKind::Split => div().w(px(1.)).h_full().bg(rgb(theme.border)),
            AdjustmentKind::Swipe => div().w(px(2.)).h_full().bg(rgb(theme.toggle_active_bg)),
            AdjustmentKind::Opacity => div()
                .size_full()
                .rounded_full()
                .bg(rgb(theme.detail_bg))
                .border_1()
                .border_color(rgb(theme.switch_active_bg)),
        };
        let down_state = state.clone();
        let key_state = state.clone();
        let inc = state.clone();
        let dec = state.clone();
        let label = if kind == AdjustmentKind::Opacity {
            jayjay_i18n::diff::image_opacity()
        } else {
            jayjay_i18n::diff::image_comparison_divider()
        };
        let handle = div()
            .id(kind.selector())
            .track_focus(&state.read(cx).focus)
            .role(Role::Slider)
            .aria_label(label.clone())
            .aria_numeric_value((fraction * 100.).round() as f64)
            .aria_min_numeric_value((min * 100.) as f64)
            .aria_max_numeric_value((max * 100.) as f64)
            .aria_numeric_value_step((Self::STEP * 100.) as f64)
            .on_a11y_action(AccessibleAction::Increment, move |_, _, cx| {
                Self::step(&inc, Self::STEP, cx)
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, _, cx| {
                Self::step(&dec, -Self::STEP, cx)
            })
            .on_key_down(move |event, _, cx| {
                let delta = match event.keystroke.key.as_str() {
                    "left" => -Self::STEP,
                    "right" => Self::STEP,
                    _ => return,
                };
                Self::step(&key_state, delta, cx);
                cx.stop_propagation();
            })
            .flex_none()
            .w(px(divider_width))
            .h_full()
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .help(if kind != AdjustmentKind::Split {
                label
            } else {
                jayjay_i18n::diff::drag_to_resize_images_double_click()
            })
            .debug_selector(move || kind.selector().to_owned())
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    down_state.read(cx).focus.clone().focus(window, cx);
                    down_state.update(cx, |state, _| {
                        state.drag_start = Some((event.position, state.fraction));
                        state.dragged = false;
                    });
                    cx.stop_propagation();
                },
            )
            .child(mark);
        if kind != AdjustmentKind::Split {
            handle
                .absolute()
                .left(relative(fraction))
                .ml(px(-divider_width / 2.))
                .top_0()
        } else {
            handle
        }
    }

    fn clamp(&self, value: f32) -> f32 {
        let (min, max) = self.kind.limits();
        value.clamp(min, max)
    }

    fn step(state: &Entity<Self>, delta: f32, cx: &mut App) {
        state.update(cx, |state, cx| {
            state.fraction = state.clamp(state.fraction + delta);
            cx.notify();
        });
    }

    pub(super) fn events(state: Entity<Self>, inset: f32) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let width = f32::from(bounds.size.width) - inset;
                let move_state = state.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Bubble || !event.dragging() || width <= 0. {
                        return;
                    }
                    move_state.update(cx, |state, cx| {
                        if let Some((origin, fraction)) = state.drag_start {
                            let movement = event.position - origin;
                            state.dragged |= movement.magnitude() > 1.;
                            state.fraction = state.clamp(fraction + f32::from(movement.x) / width);
                            cx.notify();
                            cx.stop_propagation();
                        }
                    });
                });
                let up_state = state.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                        up_state.update(cx, |state, cx| {
                            if let Some((origin, _)) = state.drag_start.take()
                                && event.click_count == 2
                                && !state.dragged
                                && (event.position - origin).magnitude() <= 1.
                            {
                                state.fraction = 0.5;
                                cx.notify();
                            }
                        });
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }
}
