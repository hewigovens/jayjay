use std::{path::PathBuf, sync::Arc};

use gpui::{
    AnyElement, App, Asset, Entity, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderImage, Size, Styled, Window, div, hash, img, px, relative, rgb, size,
};
use image::{Frame, ImageReader, Rgba, RgbaImage};
use jayjay_core::image_diff::ImageDiffMode;

use super::{
    image_adjustment::{AdjustmentKind, ImageAdjustment},
    image_diff::{file_size, image_column},
    image_zoom::{ImageZoom, zoom_handlers},
    media_diff::{media_frame, metadata_line},
};
use crate::app::theme::{Theme, ui_size};
use crate::ui::scoped_image::ScopedImage;

pub(super) fn overlay(
    images: [(&str, Size<Pixels>); 2],
    mode: ImageDiffMode,
    zoom: &Entity<ImageZoom>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let [(before, old), (after, new)] = images;
    let captions = div().flex().justify_between().children(
        [
            (jayjay_i18n::diff::before(), before, old),
            (jayjay_i18n::diff::after(), after, new),
        ]
        .map(|(label, path, size)| {
            let detail = format!(
                "{}×{} px · {}",
                f32::from(size.width),
                f32::from(size.height),
                file_size(Some(path))
            );
            div()
                .flex()
                .items_center()
                .gap(ui_size(6.))
                .child(label)
                .child(metadata_line(detail, theme))
        }),
    );
    let extent = size(old.width.max(new.width), old.height.max(new.height));
    let mut frame = media_frame(theme)
        .relative()
        .debug_selector(|| "image-preview-pane".to_owned());
    let mut body = image_column()
        .p_3()
        .gap_2()
        .text_size(ui_size(11.))
        .child(captions);
    let scoped = |path: &str, selector: &'static str, window: &mut Window, cx: &mut App| {
        ScopedImage::new(PathBuf::from(path), |image| {
            image.debug_selector(move || selector.to_owned())
        })
        .into_img(window, cx)
    };
    let before_image = scoped(before, "image-overlay-old", window, cx);
    if mode == ImageDiffMode::Swipe {
        let after_image = scoped(after, "image-overlay-new", window, cx);
        let state = ImageAdjustment::state(before, AdjustmentKind::Swipe, window, cx);
        let cut = state.read(cx).fraction;
        frame = frame
            .child(zoom.read(cx).layer(extent, before_image, old, 0.0..cut))
            .child(zoom.read(cx).layer(extent, after_image, new, cut..1.))
            .child(zoom_handlers(zoom.clone()))
            .child(ImageAdjustment::handle(&state, theme, cx))
            .child(ImageAdjustment::events(state, 0.));
    } else {
        let state = ImageAdjustment::state(before, AdjustmentKind::Opacity, window, cx);
        let fraction = state.read(cx).fraction;
        let track = div()
            .w_full()
            .h(px(4.))
            .rounded_full()
            .bg(rgb(theme.border))
            .child(
                div()
                    .w(relative(fraction))
                    .h_full()
                    .rounded_full()
                    .bg(rgb(theme.switch_active_bg)),
            );
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(jayjay_i18n::diff::image_opacity())
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .h(px(ImageAdjustment::width(theme)))
                        .flex()
                        .items_center()
                        .child(track)
                        .child(ImageAdjustment::handle(&state, theme, cx))
                        .child(ImageAdjustment::events(state, 0.)),
                ),
        );
        frame = frame.child(zoom.read(cx).layer(extent, before_image, old, 0.0..1.));
        let request = OnionLayer {
            after: after.to_owned(),
            width: f32::from(extent.width) as u32,
            height: f32::from(extent.height) as u32,
            background: theme.media_frame_bg,
        };
        match request.composite(window, cx) {
            Some(Some(image)) => {
                frame = frame.child(
                    zoom.read(cx).layer(
                        extent,
                        img(image)
                            .opacity(fraction)
                            .debug_selector(|| "image-overlay-new".into()),
                        extent,
                        0.0..1.,
                    ),
                )
            }
            Some(None) => frame = frame.child(jayjay_i18n::diff::preview_unavailable()),
            None => {}
        }
        frame = frame.child(zoom_handlers(zoom.clone()));
    }
    body.child(frame).into_any_element()
}

/// The After image on an opaque plane, so fading it over Before leaves matching pixels unchanged even halfway through.
#[derive(Clone, Hash)]
struct OnionLayer {
    after: String,
    width: u32,
    height: u32,
    background: u32,
}

impl Asset for OnionLayer {
    type Source = Self;
    type Output = Option<Arc<RenderImage>>;
    fn load(request: Self, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        request.render()
    }
}

impl OnionLayer {
    const MAX_PIXELS: u64 = 64 * 1024 * 1024;

    /// Held only while this element renders, as `ScopedImage` holds file images.
    fn composite(&self, window: &mut Window, cx: &mut App) -> Option<Option<Arc<RenderImage>>> {
        let held = self.clone();
        window.use_keyed_state(("image-onion-layer", hash(self)), cx, move |_, cx| {
            cx.on_release(move |_, cx| {
                if let Some(Some(image)) = cx.fetch_asset::<Self>(&held) {
                    cx.drop_image(image, None);
                }
                cx.remove_asset::<Self>(&held);
            })
            .detach();
        });
        window.use_asset::<Self>(self, cx)
    }

    async fn render(self) -> Option<Arc<RenderImage>> {
        if u64::from(self.width) * u64::from(self.height) > Self::MAX_PIXELS {
            return None;
        }
        let after = ImageReader::open(self.after)
            .ok()?
            .with_guessed_format()
            .ok()?
            .decode()
            .ok()?
            .into_rgba8();
        let [_, r, g, b] = self.background.to_be_bytes();
        let mut pixels = RgbaImage::from_pixel(self.width, self.height, Rgba([r, g, b, 255]));
        image::imageops::overlay(&mut pixels, &after, 0, 0);
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
    }
}
