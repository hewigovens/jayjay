use gpui::{
    DispatchPhase, Entity, EntityId, IntoElement, MouseMoveEvent, MouseUpEvent, Styled, canvas,
};

use super::RepoTabs;

/// Ends the drag wherever the button is released, or on the first move after a release the window never saw.
pub(super) fn drag_end(host: Entity<RepoTabs>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let released = host.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                released.update(cx, |tabs, cx| tabs.end_drag(cx));
            });
            window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                if !event.dragging() {
                    host.update(cx, |tabs, cx| tabs.end_drag(cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

pub(super) fn drop_zone(target: EntityId, host: Entity<RepoTabs>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble
                    && event.dragging()
                    && bounds.contains(&event.position)
                {
                    host.update(cx, |tabs, cx| {
                        tabs.drag_over(target, event.position.x, bounds.center().x, cx);
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0()
}
