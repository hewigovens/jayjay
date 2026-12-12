//! The circular avatar element and its fallback monogram.

use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, div, rgb};

use jayjay_core::{CommitAuthor, avatar};

use super::cache::cache_path;
use crate::app::theme::ui_size;
use crate::ui::scoped_image::ScopedImage;

/// Circular avatar: the cached image if present, else a colored monogram (never hits the network).
pub fn element(author: &CommitAuthor, size: f32) -> AnyElement {
    if let Some(path) = cache_path(&author.email)
        && path.exists()
    {
        return ScopedImage::new(path, |image| {
            image.w(ui_size(size)).h(ui_size(size)).rounded_full()
        })
        .into_any_element();
    }
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(ui_size(size))
        .h(ui_size(size))
        .rounded_full()
        .bg(rgb(avatar::monogram_color(&author.email)))
        .text_size(ui_size(size * 0.55))
        .text_color(rgb(0xffffff))
        .child(SharedString::from(author.monogram_initial().to_string()))
        .into_any_element()
}
