use gpui::{
    App, AppContext, Bounds, Context, Pixels, Render, SharedString, Size, Task, TaskExt,
    TitlebarOptions, Window, WindowBounds, WindowHandle, WindowOptions,
};

use super::APP_ID;
use super::theme::{Theme, observe_window_appearance};

pub fn window_options() -> WindowOptions {
    WindowOptions {
        app_id: Some(APP_ID.to_owned()),
        ..Default::default()
    }
}

pub(crate) fn centered_window_options(
    title: impl Into<SharedString>,
    size: Size<Pixels>,
    cx: &App,
) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        ..window_options()
    }
}

pub(crate) fn find_window<V: 'static>(cx: &App) -> Option<WindowHandle<V>> {
    cx.windows()
        .into_iter()
        .find_map(|handle| handle.downcast::<V>())
}

/// The window exists only once the task has run, and dropping the task cancels it; `opened` runs with the view in its window.
pub(crate) fn open_window_task<V: Render + 'static>(
    options: WindowOptions,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
    opened: impl FnOnce(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<V>>> {
    cx.open_window(options, move |window, cx| {
        let view = cx.new(|cx| {
            cx.observe_global::<Theme>(|_, cx| cx.notify()).detach();
            build(window, cx)
        });
        view.update(cx, |view, cx| {
            observe_window_appearance(window, cx);
            opened(view, window, cx);
        });
        view
    })
}

pub(crate) fn open_window<V: Render + 'static>(
    options: WindowOptions,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
    opened: impl FnOnce(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut App,
) {
    open_window_task(options, build, opened, cx).detach_and_log_err(cx);
}
