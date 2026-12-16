use gpui::{App, Bounds, Point, TitlebarOptions, WindowBounds, WindowOptions, px, size};

use super::{OnboardingCompleted, OnboardingView};
use crate::app::open_window_task;

const WINDOW_WIDTH: f32 = 480.;
const WINDOW_HEIGHT: f32 = 460.;

impl OnboardingView {
    pub(crate) fn open_window(on_finish: impl FnOnce(&mut App) + 'static, cx: &mut App) {
        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        let open = open_window_task(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(bounds.size),
                is_minimizable: false,
                titlebar: Some(TitlebarOptions {
                    title: Some(jayjay_i18n::menu::welcome_to_jayjay().into()),
                    appears_transparent: true,
                    traffic_light_position: Some(Point {
                        x: px(crate::platform::REPO_TRAFFIC_LIGHTS.0),
                        y: px(crate::platform::REPO_TRAFFIC_LIGHTS.1),
                    }),
                }),
                ..crate::app::window_options()
            },
            |_, cx| Self::new(cx),
            |_, window, cx| {
                let handle = window.window_handle();
                let mut on_finish = Some(on_finish);
                cx.subscribe(&cx.entity(), move |_, _, _: &OnboardingCompleted, cx| {
                    if let Some(on_finish) = on_finish.take() {
                        on_finish(cx);
                    }
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                })
                .detach();
            },
            cx,
        );
        cx.spawn(async move |cx| {
            if let Err(error) = open.await {
                log::error!("failed to open onboarding window: {error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    }
}
