use std::ops::Range;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, ScrollStrategy, SharedString, Size,
    StatefulInteractiveElement, Styled, Window, div, point, px, rgb, rgba, size, uniform_list,
};
use jayjay_core::SymbolLocation;

use super::preview::SymbolPreview;
use super::state::{PreviewState, SymbolPanel, file_name};
use crate::app::fonts::{self, CodeText as _};
use crate::app::theme::{Theme, ui_size, with_alpha};
use crate::diff::line::{GutterWidths, content_row};
use crate::repo::window::context_menu::ContextAction;
use crate::repo::window::{RepoModal, RepoWindow};
use crate::ui::loading::loading_status;
use crate::ui::primitives::{HelpTag, small_button};

pub(super) const PANEL_WIDTH: f32 = 680.;
const PANEL_HEIGHT: f32 = 460.;
const LIST_HEIGHT: f32 = 170.;
const ROW_HEIGHT: f32 = 24.;
const EDGE_MARGIN: f32 = 8.;

#[derive(Clone, Copy)]
enum PanelRow {
    Title { definitions: bool },
    NotDefined,
    Location(usize),
}

impl SymbolPanel {
    fn rows(&self) -> Vec<PanelRow> {
        let Some(search) = self.search() else {
            return Vec::new();
        };
        let definitions = search.definitions.len();
        let mut rows = vec![PanelRow::Title { definitions: true }];
        if definitions == 0 {
            rows.push(PanelRow::NotDefined);
        }
        rows.extend((0..definitions).map(PanelRow::Location));
        if !search.references.is_empty() {
            rows.push(PanelRow::Title { definitions: false });
            rows.extend((definitions..self.count()).map(PanelRow::Location));
        }
        rows
    }

    fn selected_row(&self) -> usize {
        let definitions = self.search().map_or(0, |search| search.definitions.len());
        self.selected
            + 1
            + usize::from(definitions == 0)
            + usize::from(self.selected >= definitions)
    }
}

impl RepoWindow {
    pub(super) fn symbol_panel(&self) -> Option<&SymbolPanel> {
        match &self.modal {
            Some(RepoModal::Symbol(panel)) => Some(panel),
            _ => None,
        }
    }

    pub(super) fn symbol_panel_mut(&mut self) -> Option<&mut SymbolPanel> {
        match &mut self.modal {
            Some(RepoModal::Symbol(panel)) => Some(panel),
            _ => None,
        }
    }

    pub(crate) fn close_symbol_panel(&mut self, cx: &mut Context<Self>) {
        self.symbols.cancel_lookup();
        self.close_modal(|modal| matches!(modal, RepoModal::Symbol(_)), cx);
    }

    pub(crate) fn handle_symbol_panel_key(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(panel) = self.symbol_panel() else {
            return false;
        };
        let (selected, last) = (panel.selected, panel.count().saturating_sub(1));
        if !event.keystroke.modifiers.modified() {
            match event.keystroke.key.as_str() {
                "up" => self.select_symbol(selected.saturating_sub(1), cx),
                "down" => self.select_symbol((selected + 1).min(last), cx),
                "home" => self.select_symbol(0, cx),
                "end" => self.select_symbol(last, cx),
                "enter" => self.show_selected_symbol(cx),
                _ => {}
            }
        }
        true
    }

    fn select_symbol(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(panel) = self.symbol_panel_mut() else {
            return;
        };
        panel.selected = ix;
        panel
            .list
            .scroll_to_item(panel.selected_row(), ScrollStrategy::Nearest);
        self.load_symbol_preview(cx);
        cx.notify();
    }

    fn show_selected_symbol(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.symbol_panel() else {
            return;
        };
        let Some(location) = panel
            .location(panel.selected)
            .filter(|location| panel.can_jump_to(location))
            .cloned()
        else {
            return;
        };
        let click = panel.click.clone();
        self.close_symbol_panel(cx);
        self.jump_to_symbol(&location.path, location.line, click, cx);
    }
}

/// Below the clicked name, above it when there is no room below, and always inside the window.
fn placement(
    name: Point<Pixels>,
    line_height: Pixels,
    viewport: Size<Pixels>,
    t: &Theme,
) -> (Point<Pixels>, Size<Pixels>) {
    let margin = px(EDGE_MARGIN);
    let room = |full: Pixels| (full - margin * 2.).max(px(0.));
    let panel = size(
        px(t.scaled_font_size(PANEL_WIDTH)).min(room(viewport.width)),
        px(t.scaled_font_size(PANEL_HEIGHT)).min(room(viewport.height)),
    );
    let below = name.y + line_height;
    let above = name.y - line_height - panel.height;
    let y = if below + panel.height + margin <= viewport.height || above < margin {
        below.min(viewport.height - panel.height - margin)
    } else {
        above
    };
    let x = name
        .x
        .min(viewport.width - panel.width - margin)
        .max(margin);
    (point(x, y.max(margin)), panel)
}

pub(crate) fn symbol_panel_overlay(
    panel: &SymbolPanel,
    is_local: bool,
    t: &Theme,
    window: &Window,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let line_height = px(t.code_line_height());
    let (origin, size) = placement(panel.click.position, line_height, window.viewport_size(), t);
    let content = match &panel.result {
        None => loading_status(
            jayjay_i18n::diff::symbol_looking_for(&panel.click.symbol),
            t,
        ),
        Some(Err(error)) => message(error.clone(), t),
        Some(Ok(_)) if panel.count() == 0 => message(
            jayjay_i18n::diff::symbol_not_defined(&panel.click.symbol).into(),
            t,
        ),
        Some(Ok(_)) => div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex_none()
                    .h(ui_size(LIST_HEIGHT))
                    .border_b_1()
                    .border_color(rgb(t.border))
                    .child(results(panel, t, cx)),
            )
            .child(preview(panel, t, cx))
            .into_any_element(),
    };
    div()
        .absolute()
        .inset_0()
        .occlude()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, _: &MouseDownEvent, _, cx| view.close_symbol_panel(cx)),
        )
        .child(
            div()
                .id("symbol-panel")
                .debug_selector(|| "symbol-panel".to_owned())
                .absolute()
                .left(origin.x)
                .top(origin.y)
                .w(size.width)
                .h(size.height)
                .flex()
                .flex_col()
                .bg(rgb(t.detail_bg))
                .border_1()
                .border_color(rgb(t.border))
                .rounded_lg()
                .shadow_lg()
                .overflow_hidden()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                })
                .child(header(panel, is_local, t, cx))
                .child(content),
        )
        .into_any_element()
}

fn header(
    panel: &SymbolPanel,
    is_local: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let selected = panel.location(panel.selected);
    let on_disk = selected.filter(|location| is_local && location.is_in_working_copy);
    let editor = on_disk.map(|location| {
        let action = ContextAction::OpenInEditor {
            path: location.path.clone().into(),
            line: Some(location.line),
        };
        small_button(
            "symbol-open-in-editor",
            crate::app::tools::open_in_editor_label(cx),
            t,
        )
        .debug_selector(|| "symbol-open-in-editor".to_owned())
        .on_click(cx.listener(move |view, _, _, cx| {
            view.close_symbol_panel(cx);
            view.dispatch_context_action(action.clone(), cx);
        }))
    });
    let show = selected
        .filter(|location| panel.can_jump_to(location))
        .map(|_| {
            small_button(
                "symbol-show-in-diff",
                jayjay_i18n::diff::symbol_show_in_diff(),
                t,
            )
            .debug_selector(|| "symbol-show-in-diff".to_owned())
            .on_click(cx.listener(|view, _, _, cx| view.show_selected_symbol(cx)))
        });
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(ui_size(8.))
        .h(ui_size(40.))
        .px(ui_size(12.))
        .border_b_1()
        .border_color(rgb(t.border))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .code_text(12., t)
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(panel.click.symbol.clone())),
        )
        .children(editor)
        .children(show)
        .into_any_element()
}

fn results(panel: &SymbolPanel, t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    let rows = panel.rows();
    let theme = t.clone();
    uniform_list(
        "symbol-results",
        rows.len(),
        cx.processor(move |view, range: Range<usize>, _, cx| {
            let Some(panel) = view.symbol_panel() else {
                return Vec::new();
            };
            range
                .filter_map(|ix| Some(result_row(panel, *rows.get(ix)?, &theme, cx)))
                .collect::<Vec<_>>()
        }),
    )
    .track_scroll(&panel.list)
    .size_full()
    .into_any_element()
}

fn result_row(
    panel: &SymbolPanel,
    row: PanelRow,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let base = div()
        .flex()
        .items_center()
        .w_full()
        .h(ui_size(ROW_HEIGHT))
        .px(ui_size(12.))
        .gap(ui_size(6.));
    match row {
        PanelRow::Title { definitions } => {
            let defined = panel.search().map_or(0, |search| search.definitions.len());
            let (title, count) = if definitions {
                (jayjay_i18n::diff::symbol_definitions(), defined)
            } else {
                (
                    jayjay_i18n::diff::symbol_references(),
                    panel.count() - defined,
                )
            };
            base.text_size(ui_size(11.))
                .text_color(rgb(t.fg_dim))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(count.to_string())
                .into_any_element()
        }
        PanelRow::NotDefined => base
            .text_size(ui_size(11.))
            .text_color(rgb(t.fg_dim))
            .child(jayjay_i18n::diff::symbol_not_defined(&panel.click.symbol))
            .into_any_element(),
        PanelRow::Location(ix) => match panel.location(ix) {
            Some(location) => location_row(ix, location, panel.selected == ix, t, cx),
            None => base.into_any_element(),
        },
    }
}

fn location_row(
    ix: usize,
    location: &SymbolLocation,
    selected: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let line = format!("{}:{}", file_name(&location.path), location.line);
    let place = match &location.container {
        Some(container) => format!("{container}  {line}"),
        None => line,
    };
    let selector = format!("symbol-row-{}:{}", location.path, location.line);
    div()
        .id(("symbol-row", ix))
        .debug_selector(move || selector.clone())
        .flex()
        .items_center()
        .w_full()
        .h(ui_size(ROW_HEIGHT))
        .px(ui_size(12.))
        .gap(ui_size(6.))
        .code_text(11., t)
        .cursor_pointer()
        .when(selected, |row| row.bg(rgb(t.selected_bg)))
        .when(!selected, |row| row.hover(|row| row.bg(rgb(t.row_alt_bg))))
        .help(location.path.clone())
        .on_click(cx.listener(move |view, event: &gpui::ClickEvent, _, cx| {
            view.select_symbol(ix, cx);
            if event.click_count() >= 2 {
                view.show_selected_symbol(cx);
            }
        }))
        .child(
            div()
                .flex_none()
                .w(ui_size(10.))
                .text_color(rgb(t.added_fg))
                .child(if location.is_added { "+" } else { "" }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(location.text.clone())),
        )
        .child(
            div()
                .flex_none()
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(place)),
        )
        .into_any_element()
}

fn preview(panel: &SymbolPanel, t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    let Some(location) = panel.location(panel.selected) else {
        return div().into_any_element();
    };
    let body = match panel.previews.get(&location.path) {
        None | Some(PreviewState::Loading(_)) => div().flex_1().into_any_element(),
        Some(PreviewState::Failed(error)) => message(error.clone(), t),
        Some(PreviewState::Loaded(preview)) => preview_lines(panel, preview, location.line, t, cx),
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(
            div()
                .flex_none()
                .px(ui_size(12.))
                .py(ui_size(6.))
                .text_size(ui_size(11.))
                .truncate()
                .child(SharedString::from(location.path.clone())),
        )
        .child(body)
        .into_any_element()
}

fn preview_lines(
    panel: &SymbolPanel,
    preview: &SymbolPreview,
    line: u32,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let lines = preview.lines.clone();
    let theme = t.clone();
    let advance = fonts::mono_advance(cx, px(t.code_font_size()));
    let widths = GutterWidths::new(preview.largest_line_number, advance);
    uniform_list(
        "symbol-preview",
        lines.len(),
        move |range: Range<usize>, _: &mut Window, _: &mut gpui::App| {
            range
                .map(|ix| {
                    let row = &lines[ix];
                    let is_target = row.line_ix + 1 == line;
                    let number = if row.col_start == 0 {
                        (row.line_ix + 1).to_string()
                    } else {
                        String::new()
                    };
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .code_text(12., &theme)
                        .child(widths.number_cell(number, &theme, theme.diff_gutter_bg))
                        .child(
                            content_row(&row.line, &theme, None, None, advance)
                                .flex_1()
                                .when(is_target, |content| {
                                    content
                                        .debug_selector(|| "symbol-preview-target".to_owned())
                                        .child(
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .bg(rgba(with_alpha(theme.selected_accent, 0x22))),
                                        )
                                }),
                        )
                })
                .collect::<Vec<_>>()
        },
    )
    .track_scroll(&panel.preview_scroll)
    .flex_1()
    .min_h_0()
    .w_full()
    .into_any_element()
}

fn message(text: SharedString, t: &Theme) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .p(ui_size(16.))
        .text_size(ui_size(12.))
        .text_color(rgb(t.fg_dim))
        .child(text)
        .into_any_element()
}
