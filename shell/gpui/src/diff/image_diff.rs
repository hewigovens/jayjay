use std::path::Path;

use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, SharedString, Styled,
    Window, rgb,
};
use jayjay_core::{DiffHunk, DiffPreview, HunkType};

use super::image_diff_split::ImageDiffSplit;
use super::image_zoom::{ImageZoom, zoomable_image};
use crate::app::theme::Theme;
use crate::diff::media_diff::{format_size, media_diff_layout, media_frame, media_pane};
use jayjay_core::diff::DiffSide;

pub fn hunk_is_image(hunk: &DiffHunk) -> bool {
    matches!(hunk.old.preview, Some(DiffPreview::Image { .. }))
        || matches!(hunk.new.preview, Some(DiffPreview::Image { .. }))
}

pub fn image_diff_view(
    hunk: &DiffHunk,
    t: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let old_path = image_path(hunk.old.preview.as_ref());
    let new_path = image_path(hunk.new.preview.as_ref());
    let zoom = ImageZoom::state(
        &hunk.path,
        old_path.as_deref(),
        new_path.as_deref(),
        window,
        cx,
    );
    let pane = |side, label, label_bg, label_fg, show_label, t: &Theme| {
        let path = match side {
            DiffSide::Old => old_path.clone(),
            DiffSide::New => new_path.clone(),
        };
        let meta = metadata_line(path.as_deref(), t);
        let viewer = image_viewer(path, side, &zoom, t, cx);
        media_pane(label, label_bg, label_fg, show_label, viewer, Some(meta))
    };
    if hunk.hunk_type != HunkType::Modified {
        return media_diff_layout(hunk.hunk_type, t, pane);
    }
    let before = pane(
        DiffSide::Old,
        jayjay_i18n::diff::before().into(),
        t.tag_removed_bg,
        t.tag_removed_fg,
        true,
        t,
    );
    let after = pane(
        DiffSide::New,
        jayjay_i18n::diff::after().into(),
        t.tag_added_bg,
        t.tag_added_fg,
        true,
        t,
    );
    ImageDiffSplit::render(&hunk.path, before, after, t, window, cx)
}

fn image_viewer(
    path: Option<String>,
    side: DiffSide,
    zoom: &Entity<ImageZoom>,
    t: &Theme,
    cx: &App,
) -> AnyElement {
    let frame = media_frame(t).debug_selector(|| "image-preview-pane".to_owned());

    match path {
        Some(p) if Path::new(&p).exists() => zoomable_image(frame, p.into(), side, zoom, cx),
        Some(_) => frame
            .text_color(rgb(t.fg_dim))
            .child(jayjay_i18n::diff::file_unavailable())
            .into_any_element(),
        None => frame
            .text_color(rgb(t.fg_dim))
            .child(SharedString::from("—"))
            .into_any_element(),
    }
}

fn metadata_line(path: Option<&str>, t: &Theme) -> AnyElement {
    let label = match path {
        Some(p) => match std::fs::metadata(p) {
            Ok(meta) => format_size(meta.len()),
            Err(_) => String::from(" "),
        },
        None => String::from(" "),
    };
    crate::diff::media_diff::metadata_line(SharedString::from(label), t)
}

fn image_path(preview: Option<&DiffPreview>) -> Option<String> {
    match preview? {
        DiffPreview::Image { path } => Some(path.clone()),
    }
}
