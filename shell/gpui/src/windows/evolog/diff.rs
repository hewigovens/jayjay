use std::sync::Arc;

use gpui::{
    AnyElement, AppContext, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, rgb, uniform_list,
};
use jayjay_core::diff::compute_file_diff;
use jayjay_core::{DiffHunk, DiffProjectionMode, projection};

use super::EvologView;
use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size};
use crate::diff::{hunk_is_image, image_diff_view, read_only_diff};
use crate::ui::icons::{glyph, icon};
use crate::ui::loading::loading_status;
use crate::ui::primitives::{no_scrollbar_gutter, placeholder, placeholder_err};
use gpui::prelude::FluentBuilder;

impl EvologView {
    pub fn selected_diff_path(&self) -> Option<&str> {
        self.current_hunk.as_ref().map(|hunk| hunk.path.as_str())
    }

    pub(crate) fn follow_file(&mut self, path: Option<String>, cx: &mut Context<Self>) {
        self.preferred_path = path;
        if !self.comparing() {
            return;
        }
        if let Some(index) = self.files.as_ref().and_then(|files| {
            files
                .iter()
                .position(|file| Some(&file.path) == self.preferred_path.as_ref())
        }) {
            self.files_expanded = false;
            self.load_file(index, cx);
        } else {
            self.selection = Default::default();
            self.load_interdiff(cx);
        }
        cx.notify();
    }

    pub(super) fn load_interdiff(&mut self, cx: &mut Context<Self>) {
        self.clear_files();
        self.refresh_interdiff(cx);
    }

    fn clear_files(&mut self) {
        self.files_expanded = false;
        self.files = None;
        self.selected_file_ix = None;
        self.current_hunk = None;
        self.current_diff = None;
    }

    pub(super) fn refresh_interdiff(&mut self, cx: &mut Context<Self>) {
        self.selection_generation = self.selection_generation.wrapping_add(1);
        let generation = self.selection_generation;
        self.file_generation = self.file_generation.wrapping_add(1);
        self.diff_error = None;
        self.diff_loading = false;
        let Some((from, to)) = self.selected_endpoints() else {
            self.clear_files();
            return;
        };
        if from == to {
            self.clear_files();
            self.files = Some(Arc::default());
            return;
        }
        self.diff_loading = true;
        let repo = self.repo.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { repo.interdiff_summary(&from, &to) })
                .await;
            let _ = this.update(cx, move |view, cx| {
                if view.selection_generation != generation {
                    return;
                }
                view.diff_loading = false;
                match result {
                    Ok(detail) => {
                        let shown = view
                            .selected_file()
                            .map(|file| file.path.clone())
                            .or_else(|| view.preferred_path.clone());
                        let index = detail
                            .diff
                            .iter()
                            .position(|file| Some(&file.path) == shown.as_ref())
                            .unwrap_or(0);
                        if detail.diff.is_empty() {
                            view.clear_files();
                        }
                        view.files = Some(Arc::new(detail.diff));
                        view.load_file(index, cx);
                    }
                    Err(error) => view.diff_error = Some(crate::app::error_text(error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn selected_file(&self) -> Option<&DiffHunk> {
        self.files.as_deref()?.get(self.selected_file_ix?)
    }

    fn load_file(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((from, to)) = self.selected_endpoints() else {
            return;
        };
        let Some((path, old_path, mode)) = self
            .files
            .as_deref()
            .and_then(|files| files.get(index))
            .map(|file| {
                let mode = projection::default_mode(file.projection.as_ref())
                    .unwrap_or(DiffProjectionMode::Raw);
                (file.path.clone(), file.old_path.clone(), mode)
            })
        else {
            return;
        };
        self.selected_file_ix = Some(index);
        if self.selected_diff_path() != Some(path.as_str()) {
            self.current_hunk = None;
            self.current_diff = None;
        }
        self.diff_error = None;
        self.diff_loading = true;
        cx.notify();
        self.file_generation = self.file_generation.wrapping_add(1);
        let generation = self.file_generation;
        let repo = self.repo.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let loaded = match old_path.as_deref() {
                        Some(old_path) => {
                            repo.interdiff_file_rename_with_mode(&from, &to, old_path, &path, mode)
                        }
                        None => repo.interdiff_file_with_mode(&from, &to, &path, mode),
                    };
                    loaded.map(|hunk| {
                        let old = hunk.old.content.clone().unwrap_or_default();
                        let new = hunk.new.content.clone().unwrap_or_default();
                        let diff = compute_file_diff(&hunk.path, &old, &new, false);
                        (hunk, diff)
                    })
                })
                .await;
            let _ = this.update(cx, move |view, cx| {
                if view.file_generation != generation {
                    return;
                }
                view.diff_loading = false;
                match result {
                    Ok((hunk, diff)) => {
                        view.current_hunk = Some(hunk);
                        view.current_diff = Some(Arc::new(diff));
                    }
                    Err(error) => view.diff_error = Some(crate::app::error_text(error)),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl EvologView {
    pub(crate) fn inspector_diff(
        &self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (from, to) = self.selected_endpoints()?;
        let file_count = self.files.as_deref().map(Vec::len);
        let content = if let Some(error) = self.diff_error.as_ref() {
            placeholder_err(error, theme)
        } else if self.diff_loading && self.files.is_none() {
            loading_status(jayjay_i18n::diff::loading_diff_ellipsis(), theme)
        } else if let Some(files) = self.files.clone() {
            if files.is_empty() {
                placeholder(
                    jayjay_i18n::evolog::no_changes_between_the_selected_versions(),
                    theme,
                )
            } else {
                comparison_content(self, files, theme, window, cx)
            }
        } else {
            placeholder(jayjay_i18n::evolog::select_a_version_to_compare_it(), theme)
        };

        Some(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(comparison_header(
                    &from,
                    &to,
                    file_count,
                    self.can_reverse_comparison(),
                    theme,
                    cx,
                ))
                .child(content)
                .into_any_element(),
        )
    }
}

fn comparison_content(
    view: &EvologView,
    files: Arc<Vec<DiffHunk>>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut Context<EvologView>,
) -> AnyElement {
    let selected_file_ix = view.selected_file_ix;
    let files_for_list = files.clone();
    let file_theme = Arc::new(theme.clone());
    let file_list = uniform_list(
        "evolog-files",
        files.len(),
        cx.processor(move |_view, range: std::ops::Range<usize>, _window, cx| {
            range
                .map(|ix| {
                    let path: SharedString = files_for_list[ix].path.clone().into();
                    let row_theme = file_theme.clone();
                    div()
                        .id(("evolog-file", ix))
                        .debug_selector({
                            let path = path.clone();
                            move || format!("evolog-file-{path}")
                        })
                        .w_full()
                        .px_2()
                        .py_1()
                        .text_size(ui_size(11.))
                        .text_color(rgb(row_theme.fg))
                        .bg(rgb(if selected_file_ix == Some(ix) {
                            row_theme.selected_bg
                        } else {
                            row_theme.detail_bg
                        }))
                        .hover(move |style| style.bg(rgb(row_theme.row_alt_bg)))
                        .cursor_pointer()
                        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                            view.files_expanded = false;
                            view.load_file(ix, cx);
                        }))
                        .child(path)
                })
                .collect()
        }),
    );

    let diff = if let Some(hunk) = view
        .current_hunk
        .as_ref()
        .filter(|hunk| hunk_is_image(hunk))
    {
        image_diff_view(hunk, true, theme, window, cx)
    } else if let Some(diff) = view.current_diff.clone() {
        read_only_diff("evolog-diff", diff, theme, cx)
    } else if view.diff_loading {
        loading_status(jayjay_i18n::evolog::loading_file_ellipsis(), theme)
    } else {
        placeholder(jayjay_i18n::diff::select_a_file(), theme)
    };
    let path = view
        .selected_file()
        .map(|file| file.path.clone())
        .unwrap_or_default();
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .child(
            div()
                .px(ui_size(14.))
                .py(ui_size(4.))
                .text_size(ui_size(12.))
                .truncate()
                .child(path),
        )
        .children(view.files_expanded.then(|| {
            div()
                .h(ui_size(26. * files.len().min(5) as f32))
                .flex_none()
                .debug_selector(|| "evolog-file-list".to_owned())
                .child(no_scrollbar_gutter(file_list).h_full())
        }))
        .child(diff)
        .into_any_element()
}

fn comparison_header(
    from: &str,
    to: &str,
    file_count: Option<usize>,
    can_reverse: bool,
    theme: &Theme,
    cx: &mut Context<EvologView>,
) -> AnyElement {
    let mut header = div()
        .id("evolog-compare-banner")
        .debug_selector(|| "evolog-compare-banner".to_owned())
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(ui_size(8.))
        .px(ui_size(14.))
        .py(ui_size(8.))
        .bg(rgb(theme.compare_bg))
        .border_b_1()
        .border_color(rgb(theme.border))
        .child(comparison_direction_button(can_reverse, theme, cx))
        .child(
            div()
                .text_size(ui_size(12.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(rgb(theme.fg))
                .child(jayjay_i18n::repo::comparing_versions()),
        )
        .child(version_label(from, theme))
        .child(icon(glyph::ARROW_RIGHT, 10., theme.fg_dim))
        .child(version_label(to, theme))
        .child(div().flex_1());

    if let Some(file_count) = file_count {
        let label = jayjay_i18n::repo::files_changed_count(file_count);
        header = header.child(
            div()
                .id("evolog-compare-files")
                .debug_selector(|| "evolog-compare-files".to_owned())
                .text_size(ui_size(11.))
                .text_color(rgb(theme.fg_dim))
                .child(label)
                .when(file_count > 1, |s| {
                    s.cursor_pointer()
                        .child(" ▾")
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.files_expanded = !view.files_expanded;
                            cx.notify();
                        }))
                }),
        );
    }

    header.into_any_element()
}

fn comparison_direction_button(
    can_reverse: bool,
    theme: &Theme,
    cx: &mut Context<EvologView>,
) -> AnyElement {
    let button = div()
        .id("evolog-compare-reverse")
        .debug_selector(|| "evolog-compare-reverse".to_owned())
        .flex()
        .items_center()
        .justify_center()
        .size(ui_size(20.))
        .rounded_md()
        .child(icon(
            glyph::ARROWS_LEFT_RIGHT,
            17.,
            if can_reverse {
                theme.compare_accent
            } else {
                theme.fg_faint
            },
        ));

    if can_reverse {
        button
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme.row_alt_bg)))
            .on_click(cx.listener(|view, _, _, cx| view.reverse_comparison(cx)))
            .into_any_element()
    } else {
        button.into_any_element()
    }
}

fn version_label(commit_id: &str, theme: &Theme) -> AnyElement {
    div()
        .max_w(ui_size(180.))
        .overflow_hidden()
        .code_text(12., theme)
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(theme.fg))
        .child(commit_id.chars().take(12).collect::<String>())
        .into_any_element()
}
