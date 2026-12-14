use std::path::Path;

use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, SharedString, Styled,
    Window, div, rgb,
};
use jayjay_core::diff::DiffSide;
use jayjay_core::image_diff::ImageDiffMode;
use jayjay_core::{DiffHunk, DiffPreview, HunkType};

use super::diff_view::image_mode_buttons;
use super::image_diff_split::split;
use super::image_overlay::overlay;
use super::image_zoom::{ImageZoom, zoomable_image};
use crate::app::config;
use crate::app::theme::Theme;
use crate::diff::media_diff::{
    format_size, media_diff_layout, media_frame, media_pane, metadata_line,
};

pub fn hunk_is_image(hunk: &DiffHunk) -> bool {
    matches!(hunk.old.preview, Some(DiffPreview::Image { .. }))
        || matches!(hunk.new.preview, Some(DiffPreview::Image { .. }))
}

pub(crate) fn compares_images(hunk: &DiffHunk) -> bool {
    let (Some(DiffPreview::Image { path: old }), Some(DiffPreview::Image { path: new })) =
        (&hunk.old.preview, &hunk.new.preview)
    else {
        return false;
    };
    match hunk.hunk_type {
        HunkType::Modified => true,
        // Previews are named by content digest, so a rename or copy with equal stems kept its bytes.
        HunkType::Renamed | HunkType::Copied => {
            Path::new(old).file_stem() != Path::new(new).file_stem()
        }
        HunkType::Added | HunkType::Removed => false,
    }
}

/// `inline_modes` draws the mode buttons above the image, for windows without a file header.
pub fn image_diff_view(
    hunk: &DiffHunk,
    inline_modes: bool,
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
        let meta = metadata_line(file_size(path.as_deref()), t);
        let viewer = image_viewer(path, side, &zoom, t, cx);
        media_pane(label, label_bg, label_fg, show_label, viewer, Some(meta))
    };
    if hunk.hunk_type != HunkType::Modified && !compares_images(hunk) {
        return media_diff_layout(hunk.hunk_type, t, pane);
    }
    let mode = ImageDiffMode::from_id(&config::current(cx).diff.image_mode);
    let view = zoom.read(cx);
    let pair = old_path
        .as_deref()
        .zip(view.natural_size(DiffSide::Old))
        .zip(new_path.as_deref().zip(view.natural_size(DiffSide::New)));
    let body = if let Some((old, new)) = pair
        && mode != ImageDiffMode::SideBySide
    {
        overlay([old, new], mode, &zoom, t, window, cx)
    } else {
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
        split(&hunk.path, before, after, t, window, cx)
    };
    if !inline_modes {
        return body;
    }
    image_column()
        .child(
            div()
                .flex()
                .justify_end()
                .px_3()
                .pt_2()
                .child(image_mode_buttons(t, cx)),
        )
        .child(body)
        .into_any_element()
}

pub(super) fn image_column() -> gpui::Div {
    div().flex().flex_col().flex_1().min_h_0().min_w_0()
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

pub(super) fn file_size(path: Option<&str>) -> String {
    path.and_then(|path| std::fs::metadata(path).ok())
        .map_or_else(|| " ".to_owned(), |meta| format_size(meta.len()))
}

fn image_path(preview: Option<&DiffPreview>) -> Option<String> {
    match preview? {
        DiffPreview::Image { path } => Some(path.clone()),
    }
}
