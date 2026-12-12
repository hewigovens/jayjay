use std::{ops::Range, path::PathBuf};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, DispatchPhase, Div, Entity,
    HitboxBehavior, Img, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement, PinchEvent, Pixels, Point, ScrollEvent,
    SharedString, Size, Styled, StyledImage, Window, canvas, div, point, px, relative,
};
use jayjay_core::diff::DiffSide;

use crate::diff::media_diff::image_size;
use crate::ui::scoped_image::ScopedImage;

/// Zoom shared by an image diff's panes, so Before and After magnify and pan together.
pub(super) struct ImageZoom {
    scale: f32,
    /// The visible center as a fraction of the zoomed image area.
    center: Point<f32>,
    /// The last drag position and the size of the pane the drag started in.
    drag: Option<(Point<Pixels>, Size<Pixels>)>,
    old_size: Option<Size<Pixels>>,
    new_size: Option<Size<Pixels>>,
}

impl ImageZoom {
    const MAX_SCALE: f32 = 16.;
    const DOUBLE_CLICK_SCALE: f32 = 2.;
    const SCROLL_LINE_HEIGHT: f32 = 20.;

    pub(super) fn state(
        file: &str,
        old_path: Option<&str>,
        new_path: Option<&str>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let key = format!(
            "image-zoom-{file}|{}|{}",
            old_path.unwrap_or_default(),
            new_path.unwrap_or_default()
        );
        let size_of = |path: Option<&str>| {
            image_size(std::io::BufReader::new(std::fs::File::open(path?).ok()?))
        };
        window.use_keyed_state(SharedString::from(key), cx, |_, _| Self {
            scale: 1.,
            center: point(0.5, 0.5),
            drag: None,
            old_size: size_of(old_path),
            new_size: size_of(new_path),
        })
    }

    pub(super) fn natural_size(&self, side: DiffSide) -> Option<Size<Pixels>> {
        match side {
            DiffSide::Old => self.old_size,
            DiffSide::New => self.new_size,
        }
    }

    pub(super) fn layer(
        &self,
        extent: Size<Pixels>,
        image: Img,
        natural: Size<Pixels>,
        clip_range: Range<f32>,
    ) -> impl IntoElement + use<> {
        let (scale, center) = (self.scale, self.center);
        canvas(
            move |bounds, window, cx| {
                let fit = (bounds.size.width / extent.width)
                    .min(bounds.size.height / extent.height)
                    .min(1.)
                    * scale;
                let origin = bounds.origin
                    + point(
                        bounds.size.width * (0.5 + (0.5 - center.x) * scale),
                        bounds.size.height * (0.5 + (0.5 - center.y) * scale),
                    )
                    - point(extent.width * fit * 0.5, extent.height * fit * 0.5);
                let mut element = image
                    .w(natural.width * fit)
                    .h(natural.height * fit)
                    .into_any_element();
                element.layout_as_root(bounds.size.map(AvailableSpace::Definite), window, cx);
                element.prepaint_at(origin, window, cx);
                element
            },
            move |bounds, mut element, window, cx| {
                let mut clip = bounds;
                clip.origin.x += bounds.size.width * clip_range.start;
                clip.size.width = bounds.size.width * (clip_range.end - clip_range.start);
                window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                    element.paint(window, cx)
                });
            },
        )
        .absolute()
        .inset_0()
    }

    fn is_zoomed(&self) -> bool {
        self.scale > 1.
    }

    /// Keeps the image point under `anchor`, a fraction of the pane, in place while the scale changes.
    fn zoom_at(&mut self, scale: f32, anchor: Point<f32>) {
        let offset = point(anchor.x - 0.5, anchor.y - 0.5);
        let target = point(
            self.center.x + offset.x / self.scale,
            self.center.y + offset.y / self.scale,
        );
        self.scale = scale.clamp(1., Self::MAX_SCALE);
        self.center = point(
            target.x - offset.x / self.scale,
            target.y - offset.y / self.scale,
        );
        self.clamp_center();
    }

    /// Moves the image by `delta`, a fraction of the pane.
    fn pan(&mut self, delta: Point<f32>) {
        self.center = point(
            self.center.x - delta.x / self.scale,
            self.center.y - delta.y / self.scale,
        );
        self.clamp_center();
    }

    fn toggle(&mut self, anchor: Point<f32>) {
        let scale = if self.is_zoomed() {
            1.
        } else {
            Self::DOUBLE_CLICK_SCALE
        };
        self.zoom_at(scale, anchor);
    }

    fn clamp_center(&mut self) {
        let half = 0.5 / self.scale;
        self.center = point(
            self.center.x.clamp(half, 1. - half),
            self.center.y.clamp(half, 1. - half),
        );
    }
}

/// Pinch, Ctrl+scroll, or double-click zooms; scrolling or dragging pans while zoomed.
pub(super) fn zoomable_image(
    frame: Div,
    path: PathBuf,
    side: DiffSide,
    zoom: &Entity<ImageZoom>,
    cx: &App,
) -> AnyElement {
    let state = zoom.read(cx);
    let (scale, center) = (state.scale, state.center);
    let image = ScopedImage::new(path, |image| {
        let image = image.debug_selector(|| "image-preview-image".to_owned());
        // Sized up from the natural size rather than ScaleDown, which would stop small images from growing.
        match state.natural_size(side) {
            Some(natural) => image
                .size_full()
                .max_w(natural.width * scale)
                .max_h(natural.height * scale)
                .object_fit(ObjectFit::Contain),
            None => image.size_full().object_fit(ObjectFit::ScaleDown),
        }
    });
    let zoom = zoom.clone();
    frame
        .relative()
        .child(
            div()
                .absolute()
                .flex()
                .items_center()
                .justify_center()
                .w(relative(scale))
                .h(relative(scale))
                .left(relative(0.5 - center.x * scale))
                .top(relative(0.5 - center.y * scale))
                .debug_selector(move || match side {
                    DiffSide::Old => "image-zoom-old".to_owned(),
                    DiffSide::New => "image-zoom-new".to_owned(),
                })
                .child(image),
        )
        .child(zoom_handlers(zoom))
        .into_any_element()
}

pub(super) fn zoom_handlers(zoom: Entity<ImageZoom>) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| register_zoom_handlers(&zoom, bounds, hitbox, window),
    )
    .absolute()
    .size_full()
}

fn register_zoom_handlers(
    zoom: &Entity<ImageZoom>,
    bounds: Bounds<Pixels>,
    hitbox: gpui::Hitbox,
    window: &mut Window,
) {
    let fraction = move |delta: Point<Pixels>| {
        point(delta.x / bounds.size.width, delta.y / bounds.size.height)
    };
    let anchor = move |position: Point<Pixels>| fraction(position - bounds.origin);

    let (state, target) = (zoom.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !target.is_hovered(window) {
            return;
        }
        state.update(cx, |zoom, cx| {
            zoom.zoom_at(zoom.scale * (1. + event.delta), anchor(event.position));
            cx.notify();
        });
        cx.stop_propagation();
    });

    let (state, target) = (zoom.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !target.is_hovered(window) {
            return;
        }
        let delta = event.delta.pixel_delta(px(ImageZoom::SCROLL_LINE_HEIGHT));
        let zooms = event.modifiers.secondary(cx);
        // Unzoomed, plain scrolling belongs to the enclosing diff list.
        if !zooms && !state.read(cx).is_zoomed() {
            return;
        }
        state.update(cx, |zoom, cx| {
            if zooms {
                let factor = (f32::from(delta.y) * 0.01).exp();
                zoom.zoom_at(zoom.scale * factor, anchor(event.position));
            } else {
                zoom.pan(fraction(delta));
            }
            cx.notify();
        });
        cx.stop_propagation();
    });

    let (state, target) = (zoom.clone(), hitbox);
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble
            || event.button != MouseButton::Left
            || !target.is_hovered(window)
        {
            return;
        }
        let handled = state.update(cx, |zoom, cx| {
            if event.click_count == 2 {
                zoom.toggle(anchor(event.position));
                cx.notify();
            } else if zoom.is_zoomed() {
                zoom.drag = Some((event.position, bounds.size));
            } else {
                return false;
            }
            true
        });
        if handled {
            cx.stop_propagation();
        }
    });

    let state = zoom.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble || !event.dragging() {
            return;
        }
        state.update(cx, |zoom, cx| {
            if let Some((last, size)) = zoom.drag {
                zoom.drag = Some((event.position, size));
                let delta = event.position - last;
                zoom.pan(point(delta.x / size.width, delta.y / size.height));
                cx.notify();
            }
        });
    });

    let state = zoom.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            state.update(cx, |zoom, _| zoom.drag = None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zoom() -> ImageZoom {
        ImageZoom {
            scale: 1.,
            center: point(0.5, 0.5),
            drag: None,
            old_size: None,
            new_size: None,
        }
    }

    #[test]
    fn zooming_keeps_the_anchor_point_still_and_stays_inside_the_image() {
        let mut zoom = zoom();
        zoom.zoom_at(4., point(0.75, 0.5));
        assert!((zoom.center.x + 0.25 / 4. - 0.75).abs() < 1e-6);

        zoom.zoom_at(4., point(1., 1.));
        zoom.pan(point(-10., -10.));
        assert_eq!(zoom.center, point(1. - 0.125, 1. - 0.125));

        zoom.toggle(point(0.2, 0.2));
        assert_eq!((zoom.scale, zoom.center), (1., point(0.5, 0.5)));
        zoom.zoom_at(100., point(0.5, 0.5));
        assert_eq!(zoom.scale, ImageZoom::MAX_SCALE);
    }
}
