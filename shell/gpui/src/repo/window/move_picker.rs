use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, SharedString, Styled, div, rgb,
};
use jayjay_core::{BookmarkInfo, ChangeInfo};

use super::dag_drag::{DagDrag, MoveFilesPayload};
use super::dag_row::{compact_id, first_line, id_cell};
use super::picker::{
    self, PickerOutcome, PickerQuery, PickerRow, PickerSection, picker_actions, picker_items,
};
use super::ref_chips;
use super::{RepoModal, RepoWindow};
use crate::app::theme::{FONT_BODY, FONT_ID, FONT_TAG, Theme, ui_size};
use crate::ui::input::LineInput;
use crate::ui::overlay::overlay_layer;
use crate::ui::primitives::capsule;

const MOVE_PICKER_WIDTH: f32 = 440.;
const MOVE_PICKER_ROW_HEIGHT: f32 = 32.;

pub(crate) enum MovePickerSource {
    Files(Arc<MoveFilesPayload>),
    DiffSelection {
        source_commit_id: String,
        line_count: usize,
    },
}

impl MovePickerSource {
    fn source_commit_id(&self) -> &str {
        match self {
            Self::Files(payload) => &payload.source_commit_id,
            Self::DiffSelection {
                source_commit_id, ..
            } => source_commit_id,
        }
    }
}

pub(crate) struct MovePickerState {
    source: MovePickerSource,
    query: PickerQuery,
}

#[derive(Clone)]
struct DestinationRow {
    change: ChangeInfo,
}

impl PickerRow for DestinationRow {
    type Action = ChangeInfo;

    fn action(&self) -> Option<ChangeInfo> {
        Some(self.change.clone())
    }
}

impl RepoWindow {
    pub(crate) fn open_move_picker(&mut self, source: MovePickerSource, cx: &mut Context<Self>) {
        self.overlays.context_menu = None;
        self.close_bookmark_picker(cx);
        self.close_repo_switcher(cx);
        let has_destinations = self
            .vm
            .read(cx)
            .graph
            .changes
            .iter()
            .any(|change| DagDrag::can_move_into(change, source.source_commit_id()));
        let mut query = PickerQuery::new();
        if has_destinations {
            query.selected = Some(0);
        }
        if self.present_modal(RepoModal::MovePicker(MovePickerState { source, query }), cx) {
            LineInput::show_for_owner(self, cx, Self::move_picker_input);
        }
    }

    pub(crate) fn close_move_picker(&mut self, cx: &mut Context<Self>) {
        if matches!(self.modal, Some(RepoModal::MovePicker(_))) {
            LineInput::hide_for_owner(self, cx, Self::move_picker_input);
            self.close_modal(|modal| matches!(modal, RepoModal::MovePicker(_)), cx);
        }
    }

    fn move_picker_query(view: &mut Self) -> Option<&mut PickerQuery> {
        match view.modal.as_mut() {
            Some(RepoModal::MovePicker(state)) => Some(&mut state.query),
            _ => None,
        }
    }

    fn move_picker_input(view: &mut Self) -> Option<&mut LineInput> {
        Self::move_picker_query(view).map(|query| &mut query.input)
    }

    pub(super) fn handle_move_picker_key(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(outcome) = self.drive_picker(
            event,
            Self::move_picker_query,
            Self::move_picker_input,
            |view, cx| view.move_picker_actions(cx),
            cx,
        ) else {
            return false;
        };
        match outcome {
            PickerOutcome::Handled => {}
            PickerOutcome::Dismiss => self.close_move_picker(cx),
            PickerOutcome::Activate(destination) => {
                self.choose_move_picker_destination(destination, cx);
            }
        }
        true
    }

    fn move_picker_query_edited(&mut self, cx: &mut Context<Self>) {
        self.picker_query_edited(
            Self::move_picker_query,
            |view, cx| view.move_picker_actions(cx),
            cx,
        );
    }

    fn move_picker_actions(&self, cx: &App) -> Vec<(ChangeInfo, usize)> {
        let Some(RepoModal::MovePicker(state)) = self.modal.as_ref() else {
            return Vec::new();
        };
        picker_actions(&destination_sections(
            state,
            &self.vm.read(cx).graph.changes,
        ))
    }

    fn choose_move_picker_destination(&mut self, destination: ChangeInfo, cx: &mut Context<Self>) {
        LineInput::hide_for_owner(self, cx, Self::move_picker_input);
        let Some(RepoModal::MovePicker(state)) = self
            .modal
            .take_if(|modal| matches!(modal, RepoModal::MovePicker(_)))
        else {
            return;
        };
        cx.notify();
        match state.source {
            MovePickerSource::Files(payload) => {
                self.move_files_into_change(&payload, &destination, cx);
            }
            MovePickerSource::DiffSelection {
                source_commit_id,
                line_count,
            } => {
                self.move_diff_edit_selection_into(&source_commit_id, line_count, &destination, cx);
            }
        }
    }
}

pub(crate) fn render_move_picker(
    state: &MovePickerState,
    changes: &[ChangeInfo],
    bookmarks: &[BookmarkInfo],
    t: &Theme,
    view: &Entity<RepoWindow>,
    ime_focus: Option<FocusHandle>,
) -> AnyElement {
    let header = picker::header(
        "move-picker-filter",
        &state.query,
        LineInput::ime_layer(
            view.clone(),
            ime_focus,
            RepoWindow::move_picker_input,
            RepoWindow::move_picker_query_edited,
        ),
        [],
        t,
    );
    let has_any = changes
        .iter()
        .any(|change| DagDrag::can_move_into(change, state.source.source_commit_id()));
    let row_view = view.clone();
    let bookmarks = bookmarks.to_vec();
    let panel = picker::panel(
        "move-picker-panel",
        MOVE_PICKER_WIDTH,
        header,
        picker_items(
            destination_sections(state, changes),
            state.query.selected,
            if has_any {
                jayjay_i18n::repo::no_matches()
            } else {
                jayjay_i18n::repo::no_destination_changes()
            },
        ),
        &state.query,
        t,
        move |entry, selected, t| destination_row(entry, selected, &bookmarks, t, &row_view),
    );
    let close_view = view.clone();
    overlay_layer()
        .id("move-picker-backdrop")
        .debug_selector(|| "move-picker-backdrop".to_owned())
        .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, _, cx| {
            close_view.update(cx, |view, cx| view.close_move_picker(cx));
        })
        .child(
            div()
                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                })
                .child(panel),
        )
        .into_any_element()
}

fn destination_sections(
    state: &MovePickerState,
    changes: &[ChangeInfo],
) -> Vec<PickerSection<DestinationRow>> {
    let rows = changes
        .iter()
        .filter(|change| DagDrag::can_move_into(change, state.source.source_commit_id()))
        .cloned()
        .map(|change| DestinationRow { change })
        .collect();
    PickerSection::filtered(
        "move-picker-changes",
        None,
        rows,
        state.query.input.text(),
        destination_search_text,
    )
    .into_iter()
    .collect()
}

fn destination_search_text(row: &DestinationRow) -> String {
    let change = &row.change;
    let mut parts = vec![change.change_id.id.clone()];
    let summary = first_line(&change.description);
    if !summary.is_empty() {
        parts.push(summary);
    }
    if change.is_working_copy {
        parts.push("@".to_owned());
    }
    parts.extend(change.bookmarks.iter().cloned());
    parts.join(" ")
}

fn destination_row(
    entry: DestinationRow,
    selected: bool,
    bookmarks: &[BookmarkInfo],
    t: &Theme,
    view: &Entity<RepoWindow>,
) -> AnyElement {
    let change = entry.change;
    let short_id = compact_id(&change.change_id);
    let summary = first_line(&change.description);
    let click_view = view.clone();
    let click_change = change.clone();
    let mut row = picker::row(
        format!("move-picker-change-{}", change.commit_id.id),
        selected,
        MOVE_PICKER_ROW_HEIGHT,
        t,
    )
    .gap(ui_size(6.))
    .cursor_pointer()
    .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, _, cx| {
        cx.stop_propagation();
        let target = click_change.clone();
        click_view.update(cx, |view, cx| {
            view.choose_move_picker_destination(target, cx);
        });
    })
    .child(id_cell(
        &short_id,
        change.change_id.short_len,
        t.change_id_prefix,
        FONT_ID,
        t,
    ));
    if change.is_working_copy {
        row = row.child(capsule("@", t.tag_wc_bg, t.tag_wc_fg, FONT_TAG));
    }
    for name in &change.bookmarks {
        row = row.child(ref_chips::bookmark_chip(
            SharedString::from(name.clone()),
            BookmarkInfo::is_conflicted_name(bookmarks, name),
            false,
            FONT_TAG,
            t,
        ));
    }
    let summary_el = if summary.is_empty() {
        div()
            .flex_1()
            .min_w_0()
            .text_size(ui_size(FONT_BODY))
            .text_color(rgb(t.fg_faint))
            .truncate()
            .child(jayjay_i18n::repo::no_description_placeholder())
    } else {
        div()
            .flex_1()
            .min_w_0()
            .text_size(ui_size(FONT_BODY))
            .text_color(rgb(t.fg))
            .truncate()
            .child(SharedString::from(summary))
    };
    row.child(summary_el).into_any_element()
}
