use std::sync::Arc;

use gpui::{
    AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgb,
    uniform_list,
};
use jayjay_core::ChangeInfo;

use crate::app::actions::{CloseWindow, Dismiss};
use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size};
use crate::repo::window::{compact_id, format_when, id_cell};
use crate::ui::icons::{self, glyph};
use crate::ui::loading::loading_status;
use crate::ui::pane_drag::TrackPaneDrag as _;
use crate::ui::primitives::{
    HelpTag, capsule, icon_button, no_scrollbar_gutter, placeholder, placeholder_err, small_button,
};
use crate::ui::resize_handle::resize_handle;

use super::context_menu::render_menu;
use super::{FileHistoryEndpoint, FileHistoryView, diff};

impl Render for FileHistoryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::app::theme::theme_for_window(window, cx).clone();
        let count = self.history.as_ref().map(|h| h.len()).unwrap_or(0);
        let menu = self
            .menu
            .as_ref()
            .map(|menu| render_menu(menu, &t, &cx.entity()));

        let body = if self.loading {
            loading_status(jayjay_i18n::history::loading_history_ellipsis(), &t)
        } else if let Some(err) = self.error.clone() {
            placeholder_err(&err, &t)
        } else if let Some(history) = self.history.clone() {
            if history.is_empty() {
                placeholder(jayjay_i18n::repo::no_revisions_modified_this_file(), &t)
            } else {
                history_body(self, history, &t, window, cx)
            }
        } else {
            placeholder(jayjay_i18n::history::unable_to_load_history(), &t)
        };

        let mut root = div()
            .font_family(crate::app::fonts::interface())
            .track_focus(&self.focus_handle)
            .key_context("FileHistoryView")
            .on_action(cx.listener(|_, _: &CloseWindow, window, _cx| {
                window.remove_window();
            }))
            .on_action(cx.listener(|view, _: &Dismiss, window, cx| {
                view.dismiss(window, cx);
            }))
            .on_key_down(cx.listener(Self::on_key))
            .track_pane_drag(
                self.list_layout.is_dragging(),
                FileHistoryView::drag_list_to,
                FileHistoryView::end_list_drag,
                cx,
            )
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(t.detail_bg))
            .text_color(rgb(t.fg))
            .child(header(self, count, &t, cx))
            .child(body);
        if let Some(menu) = menu {
            root = root.child(menu);
        }
        root
    }
}

fn header(
    view: &FileHistoryView,
    count: usize,
    t: &Theme,
    cx: &mut Context<FileHistoryView>,
) -> AnyElement {
    let revisions = jayjay_i18n::history::revision_count(count);
    div()
        .flex()
        .flex_col()
        .bg(rgb(t.header_bg))
        .border_b_1()
        .border_color(rgb(t.border))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(ui_size(8.))
                .px(ui_size(16.))
                .pt(ui_size(10.))
                .child(icons::icon(glyph::FILE_CODE, 14., t.fg_dim))
                .child(
                    div()
                        .code_text(12., t)
                        .text_color(rgb(t.fg))
                        .child(view.path.clone()),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(ui_size(11.))
                        .text_color(rgb(t.fg_dim))
                        .child(SharedString::from(revisions)),
                ),
        )
        .child(comparison_bar(view, t, cx))
        .into_any_element()
}

fn comparison_bar(
    view: &FileHistoryView,
    t: &Theme,
    cx: &mut Context<FileHistoryView>,
) -> AnyElement {
    let mut bar = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(8.))
        .px(ui_size(16.))
        .py(ui_size(8.));
    if let Some(base) = view.comparison.base() {
        bar = bar
            .child(endpoint_label(
                "base",
                &jayjay_i18n::repo::base(),
                base,
                t.compare_accent,
                t,
            ))
            .child(
                icon_button(
                    "file-history-swap",
                    glyph::ARROWS_LEFT_RIGHT,
                    12.,
                    22.,
                    20.,
                    t.fg_dim,
                    t,
                )
                .debug_selector(|| "file-history-swap".to_owned())
                .help(jayjay_i18n::repo::swap_base_and_target())
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.swap_endpoints(cx))),
            );
    }
    if let Some(target) = view.comparison.target() {
        bar = bar.child(endpoint_label(
            "target",
            &jayjay_i18n::repo::target(),
            target,
            t.selected_accent,
            t,
        ));
    } else {
        bar = bar.child(
            div()
                .text_size(ui_size(11.))
                .text_color(rgb(t.fg_dim))
                .child(jayjay_i18n::repo::select_a_revision()),
        );
    }
    bar = bar.child(div().flex_1()).child(pin_button(view, t, cx));
    if view.comparison.is_pinned() {
        bar = bar.child(
            small_button("file-history-clear", jayjay_i18n::common::clear(), t)
                .debug_selector(|| "file-history-clear".to_owned())
                .help(jayjay_i18n::repo::clear_the_pinned_base_esc())
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.clear_base(cx))),
        );
    }
    bar.into_any_element()
}

fn pin_button(view: &FileHistoryView, t: &Theme, cx: &mut Context<FileHistoryView>) -> AnyElement {
    let mut button = small_button("file-history-pin", jayjay_i18n::repo::pin_as_base(), t)
        .debug_selector(|| "file-history-pin".to_owned())
        .help(jayjay_i18n::repo::pin_the_selected_revision_as_the());
    if view.comparison.target().is_some() {
        button = button.on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.pin_selected(cx)));
    } else {
        button = button.opacity(0.45);
    }
    button.into_any_element()
}

fn endpoint_label(
    id: &str,
    role: &str,
    endpoint: &FileHistoryEndpoint,
    color: u32,
    t: &Theme,
) -> AnyElement {
    let selector = format!(
        "file-history-{id}-{}-{}",
        endpoint.change_id.id, endpoint.commit_id.id
    );
    let change_id = compact_id(&endpoint.change_id);
    let commit_id = compact_id(&endpoint.commit_id);
    let help =
        jayjay_i18n::history::endpoint_help(role, &endpoint.change_id.id, &endpoint.commit_id.id);
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(4.))
        .help(help)
        .child(
            div()
                .text_size(ui_size(10.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(color))
                .child(role.to_owned()),
        )
        .child(id_cell(
            &change_id,
            endpoint.change_id.short_len,
            t.change_id_prefix,
            11.,
            t,
        ))
        .child(
            div()
                .code_text(11., t)
                .text_color(rgb(t.fg_dim))
                .child(commit_id),
        )
        .into_any_element()
}

fn history_body(
    view: &FileHistoryView,
    history: Arc<Vec<ChangeInfo>>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut Context<FileHistoryView>,
) -> AnyElement {
    let count = history.len();
    let theme_for_rows = Arc::new(theme.clone());
    let base_commit = view
        .comparison
        .base()
        .map(|endpoint| endpoint.commit_id.id.clone());
    let target_commit = view
        .comparison
        .target()
        .map(|endpoint| endpoint.commit_id.id.clone());
    let scroll = view.history_scroll.clone();
    let list = uniform_list(
        "file-history",
        count,
        cx.processor(move |_this, range: std::ops::Range<usize>, _w, cx| {
            range
                .map(|ix| {
                    history_row(
                        history[ix].clone(),
                        base_commit.clone(),
                        target_commit.clone(),
                        theme_for_rows.clone(),
                        cx,
                    )
                })
                .collect()
        }),
    );
    let list_width = view
        .list_layout
        .fitted(f32::from(window.viewport_size().width));
    div()
        .flex()
        .flex_row()
        .flex_1()
        .min_h_0()
        .child(
            div()
                .w(px(list_width))
                .h_full()
                .flex_none()
                .child(no_scrollbar_gutter(list).h_full().track_scroll(&scroll)),
        )
        .child(resize_handle(
            "file-history-list-resize-handle",
            theme,
            |view: &mut FileHistoryView, x, viewport_width, cx| {
                view.start_list_drag(x, viewport_width, cx)
            },
            cx,
        ))
        .child(diff::comparison_diff(view, theme, window, cx))
        .into_any_element()
}

fn history_row(
    entry: ChangeInfo,
    base_commit: Option<String>,
    target_commit: Option<String>,
    t: Arc<Theme>,
    cx: &mut Context<FileHistoryView>,
) -> AnyElement {
    let short_id = compact_id(&entry.change_id);
    let when = format_when(entry.author.timestamp_millis);
    let description = if entry.description.trim().is_empty() {
        jayjay_i18n::repo::no_description_placeholder()
    } else {
        entry
            .description
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_owned()
    };
    let author = entry.author.name.clone();
    let commit_id = entry.commit_id.id.clone();
    let selected = target_commit.as_deref() == Some(commit_id.as_str());
    let role = if base_commit.as_deref() == Some(commit_id.as_str()) {
        Some((jayjay_i18n::repo::base(), t.compare_accent, t.compare_bg))
    } else if selected {
        Some((
            jayjay_i18n::repo::target(),
            t.selected_accent,
            t.selected_bg,
        ))
    } else {
        None
    };
    // Divergent revisions share a change id, so the row key is the commit id.
    let selector = format!("file-history-row-{commit_id}");
    let entry_for_click = entry.clone();
    let entry_for_menu = entry.clone();

    let mut row = div()
        .id(SharedString::from(commit_id))
        .debug_selector(move || selector)
        .flex()
        .flex_col()
        .w_full()
        .gap(ui_size(2.))
        .px(ui_size(16.))
        .py(ui_size(10.))
        .border_b_1()
        .border_color(rgb(t.row_border))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                view.select_entry(&entry_for_menu, cx);
                view.open_menu(event.position, entry_for_menu.clone(), cx);
                window.focus(&view.focus_handle, cx);
            }),
        )
        .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
            view.select_entry(&entry_for_click, cx);
            if event.click_count() == 2 {
                view.reveal_entry(&entry_for_click, window, cx);
            } else {
                window.focus(&view.focus_handle, cx);
            }
        }));
    if selected {
        row = row.bg(rgb(t.selected_bg));
    } else {
        let hover = t.row_alt_bg;
        row = row.hover(move |style| style.bg(rgb(hover)));
    }

    row.child(
        div()
            .flex()
            .flex_row()
            .items_baseline()
            .gap(ui_size(8.))
            .child(id_cell(
                &short_id,
                entry.change_id.short_len,
                t.change_id_prefix,
                11.,
                &t,
            ))
            .child(
                div()
                    .text_size(ui_size(11.))
                    .text_color(rgb(t.fg_dim))
                    .child(SharedString::from(author)),
            )
            .child(div().flex_1())
            .children(role.map(|(label, fg, bg)| capsule(label, bg, fg, 9.)))
            .child(
                div()
                    .text_size(ui_size(10.))
                    .text_color(rgb(t.fg_faint))
                    .child(SharedString::from(when)),
            ),
    )
    .child(
        div()
            .w_full()
            .truncate()
            .text_size(ui_size(12.))
            .text_color(rgb(t.fg))
            .child(SharedString::from(description)),
    )
    .into_any_element()
}
