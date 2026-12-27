use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Pixels, ScrollHandle, Styled, UniformListScrollHandle, canvas,
    div, fill, point, px, rgba, size,
};

use crate::app::theme::Theme;

pub(crate) const SCROLLBAR_WIDTH: f32 = 10.;
const THUMB_WIDTH: f32 = 4.;
const THUMB_INSET: f32 = 3.;
const MIN_THUMB_HEIGHT: f32 = 32.;

#[derive(Debug, Clone, Copy)]
struct ScrollMetrics {
    viewport_height: f32,
    max_scroll: f32,
    scroll_y: f32,
}

impl ScrollMetrics {
    fn measure(scroll: &ScrollHandle) -> Option<Self> {
        let metrics = Self {
            viewport_height: f32::from(scroll.bounds().size.height),
            max_scroll: f32::from(scroll.max_offset().y),
            scroll_y: -f32::from(scroll.offset().y),
        };
        (metrics.viewport_height > 0. && metrics.max_scroll > 0.).then_some(metrics)
    }

    fn thumb_height(self) -> f32 {
        let content_height = self.viewport_height + self.max_scroll;
        (self.viewport_height / content_height * self.viewport_height)
            .max(MIN_THUMB_HEIGHT)
            .min(self.viewport_height)
    }

    fn thumb_travel(self) -> f32 {
        self.viewport_height - self.thumb_height()
    }

    fn thumb_top(self) -> f32 {
        self.scroll_y.clamp(0., self.max_scroll) / self.max_scroll * self.thumb_travel()
    }

    fn scroll_y_at(self, track_y: f32) -> f32 {
        let travel = self.thumb_travel();
        if travel <= 0. {
            return 0.;
        }
        (track_y - self.thumb_height() / 2.).clamp(0., travel) / travel * self.max_scroll
    }
}

/// Takes `content_height` because the handle still describes the previous rows until the new ones are laid out.
pub(crate) fn vertical_uniform_scrollbar<T: 'static>(
    scroll: &UniformListScrollHandle,
    content_height: Pixels,
    theme: &Theme,
    cx: &Context<T>,
) -> Option<AnyElement> {
    let scroll = scroll.0.borrow().base_handle.clone();
    let viewport_height = scroll.bounds().size.height;
    (viewport_height > px(0.) && content_height > viewport_height)
        .then(|| scrollbar_widget(scroll, theme, cx))
}

pub(crate) fn vertical_scrollbar<T: 'static>(
    scroll: ScrollHandle,
    theme: &Theme,
    cx: &Context<T>,
) -> Option<AnyElement> {
    ScrollMetrics::measure(&scroll)?;
    Some(scrollbar_widget(scroll, theme, cx))
}

fn scrollbar_widget<T: 'static>(
    scroll: ScrollHandle,
    theme: &Theme,
    cx: &Context<T>,
) -> AnyElement {
    let track_color = rgba(((theme.border as u64) << 8) as u32 | 0x66);
    let thumb_color = rgba(((theme.fg_faint as u64) << 8) as u32 | 0xd0);
    let pressed = scroll.clone();
    let dragged = scroll.clone();

    div()
        .absolute()
        .top(px(0.))
        .right(px(0.))
        .w(px(SCROLLBAR_WIDTH))
        .h_full()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |_view, ev: &MouseDownEvent, _window, cx| {
                scroll_to_window_y(&pressed, ev.position.y);
                cx.notify();
            }),
        )
        .on_mouse_move(cx.listener(move |_view, ev: &MouseMoveEvent, _window, cx| {
            if ev.dragging() {
                scroll_to_window_y(&dragged, ev.position.y);
                cx.notify();
            }
        }))
        .child(
            div()
                .absolute()
                .top(px(0.))
                .right(px(THUMB_INSET))
                .w(px(THUMB_WIDTH))
                .h_full()
                .rounded_full()
                .bg(track_color)
                .child(
                    // Placed while painting: a requested scroll only lands once the rows are laid out.
                    canvas(
                        |_, _, _| {},
                        move |track, _, window, _| {
                            let Some(metrics) = ScrollMetrics::measure(&scroll) else {
                                return;
                            };
                            let thumb = Bounds::new(
                                track.origin + point(px(0.), px(metrics.thumb_top())),
                                size(track.size.width, px(metrics.thumb_height())),
                            );
                            window.paint_quad(
                                fill(thumb, thumb_color).corner_radii(px(THUMB_WIDTH / 2.)),
                            );
                        },
                    )
                    .size_full(),
                ),
        )
        .into_any_element()
}

fn scroll_to_window_y(scroll: &ScrollHandle, window_y: Pixels) {
    let Some(metrics) = ScrollMetrics::measure(scroll) else {
        return;
    };
    let track_y = f32::from(window_y - scroll.bounds().origin.y);
    scroll.set_offset(point(scroll.offset().x, px(-metrics.scroll_y_at(track_y))));
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, Render, ScrollStrategy, TestAppContext, Window, uniform_list};

    use super::*;

    #[test]
    fn sizes_and_places_the_thumb() {
        let metrics = ScrollMetrics {
            viewport_height: 200.,
            max_scroll: 800.,
            scroll_y: 400.,
        };
        assert_eq!(metrics.thumb_height(), 40.);
        assert_eq!(metrics.thumb_top(), 80.);
    }

    struct Rows(UniformListScrollHandle);

    impl Render for Rows {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let rows = uniform_list("rows", 100, |range, _, _| {
                range.map(|_| div().h(px(20.))).collect()
            });
            div()
                .relative()
                .size(px(200.))
                .child(rows.track_scroll(&self.0).h_full())
                .children(vertical_uniform_scrollbar(
                    &self.0,
                    px(2000.),
                    &Theme::light(),
                    cx,
                ))
        }
    }

    #[gpui::test]
    fn clicking_the_track_scrolls_uniform_rows(cx: &mut TestAppContext) {
        let (rows, cx) = cx.add_window_view(|_, _| Rows(UniformListScrollHandle::new()));
        rows.update(cx, |rows, cx| {
            rows.0.scroll_to_item(99, ScrollStrategy::Top);
            cx.notify();
        });
        cx.run_until_parked();
        let offset = |cx: &mut gpui::VisualTestContext| {
            rows.read_with(cx, |rows, _| rows.0.0.borrow().base_handle.offset().y)
        };
        assert_eq!(offset(cx), px(-1800.));

        cx.simulate_click(point(px(195.), px(100.)), Modifiers::default());
        assert_eq!(offset(cx), px(-900.));
    }
}
