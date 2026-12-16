use crate::app::fonts;
use crate::app::theme::{Theme, ui_size};
use crate::repo::window::{compact_id, format_relative, format_when, id_cell};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::{HelpTag, capsule};
use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use jayjay_core::{EvologEntry, EvologRow, OpLogEntry, ShortId};

pub(crate) struct HistoryRow<'a> {
    selector: String,
    operation: &'a str,
    title: String,
    detail: Option<String>,
    identifier: Option<&'a ShortId>,
    millis: i64,
    current: bool,
}

impl<'a> HistoryRow<'a> {
    pub(crate) fn operation(entry: &'a OpLogEntry) -> Self {
        Self {
            selector: format!("operation-log-row-{}", entry.id.id),
            operation: &entry.description,
            title: description_label(&entry.description),
            detail: None,
            identifier: Some(&entry.id),
            millis: entry.timestamp_millis,
            current: entry.is_current,
        }
    }

    pub(crate) fn version(entry: &'a EvologEntry, row: EvologRow) -> Self {
        let (selector, title, detail, identifier) = if row.is_collapsed_run() {
            (
                format!("evolog-snapshot-run-{}-{}", row.start, row.count),
                jayjay_i18n::evolog::snapshot_count(row.count),
                None,
                None,
            )
        } else {
            let raw = &entry.operation;
            let title = if entry.is_snapshot()
                || [
                    "describe commit ",
                    "rebase commit ",
                    "squash commits ",
                    "split commit ",
                    "new empty commit",
                ]
                .iter()
                .any(|prefix| raw.starts_with(prefix))
            {
                raw.split_whitespace().next().unwrap_or_default().to_owned()
            } else {
                description_label(raw)
            };
            (
                format!("evolog-row-{}", entry.commit_id.id),
                title,
                Some(description_label(&entry.description)),
                Some(&entry.commit_id),
            )
        };
        Self {
            selector,
            operation: &entry.operation,
            title,
            detail,
            identifier,
            millis: entry.timestamp_millis,
            current: false,
        }
    }

    fn selectors(&self) -> (String, String) {
        let selector = &self.selector;
        match (self.detail.is_some(), self.identifier) {
            (true, Some(id)) => (format!("{selector}-label"), format!("commit-{}", id.id)),
            (_, None) => (format!("{selector}-label"), String::new()),
            _ if self.current => (
                "operation-log-current-description".into(),
                "operation-log-current-id".into(),
            ),
            _ => (
                "operation-log-description".into(),
                "operation-log-id".into(),
            ),
        }
    }

    pub(crate) fn render(
        self,
        selected: bool,
        width: Option<f32>,
        t: &Theme,
        cx: &App,
    ) -> Stateful<Div> {
        let (description_selector, id_selector) = self.selectors();
        let Self {
            selector,
            operation,
            title,
            detail,
            identifier,
            millis,
            current: is_current,
        } = self;
        let has_detail = detail.is_some();
        let short_id = identifier.map(compact_id).unwrap_or_default();
        let timestamp = format_when(millis);
        let label = if let Some(detail) = &detail {
            format!("{title} · {detail} · {timestamp}")
        } else {
            format!("{title} · {timestamp}")
        };
        let accessible = if is_current {
            format!("{} {label} {short_id}", jayjay_i18n::repo::current_badge())
        } else {
            format!("{label} {short_id}")
        };
        let advance = f32::from(fonts::mono_advance(cx, px(t.scaled_font_size(11.))));
        // Reserve both insets, the icon, two gaps and the operation id.
        let text_room = width.unwrap_or_default()
            - t.scaled_font_size(32. + 14. + 20.)
            - advance * short_id.len() as f32;
        let show_badge = is_current
            && text_room
                >= f32::from(text_width(
                    &jayjay_i18n::repo::current_badge(),
                    px(t.scaled_font_size(9.)),
                    cx,
                )) + t.scaled_font_size(6. + 12. + 80.);
        let subtitle = detail.unwrap_or_else(|| {
            if text_room < f32::from(text_width(&timestamp, px(t.scaled_font_size(11.)), cx)) {
                format_relative(millis)
            } else {
                timestamp
            }
        });
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .aria_label(accessible)
            .help(label)
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(ui_size(10.))
            .w_full()
            .min_w_0()
            .px(ui_size(16.))
            .py(ui_size(8.))
            .bg(rgb(if selected {
                t.selected_bg
            } else {
                t.sidebar_bg
            }))
            .border_b_1()
            .border_color(rgb(t.sidebar_row_border))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(t.sidebar_row_alt_bg)))
            .children((is_current && !show_badge).then(|| {
                div()
                    .debug_selector(|| "operation-log-current-marker".to_owned())
                    .absolute()
                    .left_0()
                    .top_0()
                    .h_full()
                    .w(px(3.))
                    .bg(rgb(t.selected_accent))
            }))
            .child(icons::icon(operation_glyph(operation), 14., t.fg_dim))
            .child(history_text(
                title,
                subtitle,
                description_selector,
                has_detail,
                show_badge,
                t,
                cx,
            ))
            .child(if let Some(identifier) = identifier {
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(ui_size(3.))
                    .child(
                        div()
                            .debug_selector(move || id_selector.clone())
                            .child(id_cell(
                                &short_id,
                                identifier.short_len,
                                t.change_id_prefix,
                                11.,
                                t,
                            )),
                    )
                    .children(has_detail.then(|| {
                        div()
                            .text_size(ui_size(11.))
                            .text_color(rgb(t.fg_faint))
                            .child(format_relative(millis))
                    }))
                    .into_any_element()
            } else {
                icons::icon(glyph::CARET_RIGHT, 12., t.fg_dim).into_any_element()
            })
    }
}

fn history_text(
    title: String,
    subtitle: String,
    description_selector: String,
    has_detail: bool,
    show_badge: bool,
    t: &Theme,
    cx: &App,
) -> Div {
    let description_width = text_width(&title, px(t.scaled_font_size(13.)), cx);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(ui_size(3.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(ui_size(6.))
                .min_w_0()
                .child(
                    div()
                        .debug_selector(move || description_selector.clone())
                        .w(description_width)
                        .flex_shrink_1()
                        .min_w_0()
                        .truncate()
                        .text_size(ui_size(13.))
                        .text_color(rgb(t.fg))
                        .child(SharedString::from(title)),
                )
                .children(show_badge.then(|| current_badge(t))),
        )
        .child(
            div()
                .truncate()
                .text_size(ui_size(11.))
                .text_color(rgb(if has_detail { t.fg_dim } else { t.fg_faint }))
                .child(SharedString::from(subtitle)),
        )
}

fn current_badge(t: &Theme) -> AnyElement {
    div()
        .debug_selector(|| "operation-log-current-badge".to_owned())
        .flex_none()
        .child(capsule(
            jayjay_i18n::repo::current_badge(),
            t.toggle_active_bg,
            t.toggle_active_fg,
            9.,
        ))
        .into_any_element()
}

fn text_width(text: &str, font_size: gpui::Pixels, cx: &App) -> gpui::Pixels {
    px(f32::from(fonts::ui_text_width(cx, text, font_size)).ceil() + 2.)
}

fn description_label(description: &str) -> String {
    let trimmed = description.trim();
    if trimmed.is_empty() {
        jayjay_i18n::repo::no_description_placeholder()
    } else {
        trimmed.lines().next().unwrap_or("").trim().to_owned()
    }
}

fn operation_glyph(description: &str) -> &'static str {
    let description = description.to_ascii_lowercase();
    if description.contains("bookmark") {
        glyph::BOOKMARK
    } else if description.contains("rebase")
        || description.contains("parallelize")
        || description.contains("merge")
    {
        glyph::GIT_BRANCH
    } else if description.contains("restore") || description.contains("undo") {
        glyph::ARROW_CIRCLE_RIGHT
    } else if description.contains("fetch") {
        glyph::ARROW_DOWN
    } else if description.contains("push") {
        glyph::ARROW_UP
    } else if description.contains("new ") {
        glyph::PLUS
    } else if description.contains("describe") || description.contains("edit") {
        glyph::PENCIL
    } else if description.contains("commit") {
        glyph::CHECK
    } else {
        glyph::HISTORY
    }
}
