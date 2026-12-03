use gpui::ScrollStrategy;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ListOffset, MouseButton, MouseDownEvent, ParentElement, SharedString, Styled, div, px, rgb,
};
use jayjay_core::{BookmarkFilterTarget, BookmarkInfo};

mod entry;
mod rows;

use entry::BookmarkPickerEntry;

use super::overlay_state::OverlayState;
use super::picker::{
    self, PickerOutcome, PickerQuery, PickerSection, picker_actions, picker_items,
};
use super::{PanelBoundsSlot, RepoWindow};
use crate::app::fonts::ui_text_width;
use crate::app::theme::{Theme, ui_size};
use crate::ui::icons::{self, glyph};
use crate::ui::input::LineInput;
use crate::ui::navigation::{ListNav, ListNavKeys, list_nav_from_key};
use rows::{bookmark_row, bookmark_sections};

const MIN_PANEL_WIDTH: f32 = 280.;
const MAX_PANEL_WIDTH: f32 = 480.;

pub(crate) struct BookmarkPickerState {
    pub(super) query: PickerQuery,
    /// Measured once on open over every name, so filtering and expanding never resize the panel.
    width: f32,
}

impl RepoWindow {
    pub(crate) fn open_bookmark_picker(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_os = "macos"))]
        {
            self.app_menu = None;
        }
        self.overlays.context_menu = None;
        self.close_repo_switcher(cx);
        let sections = bookmark_sections("", true, &self.vm.read(cx).graph.bookmarks);
        self.overlays.bookmark_picker = Some(BookmarkPickerState {
            query: PickerQuery::new(),
            width: panel_width(&sections, cx),
        });
        LineInput::show_for_owner(self, cx, Self::bookmark_picker_input);
        cx.notify();
    }

    fn bookmark_picker_query(view: &mut Self) -> Option<&mut PickerQuery> {
        view.overlays
            .bookmark_picker
            .as_mut()
            .map(|state| &mut state.query)
    }

    fn bookmark_picker_input(view: &mut Self) -> Option<&mut LineInput> {
        Self::bookmark_picker_query(view).map(|query| &mut query.input)
    }

    pub(super) fn toggle_remote_bookmarks(&mut self, cx: &mut Context<Self>) {
        let expanded = !self.overlays.remote_bookmarks_expanded;
        self.overlays.remote_bookmarks_expanded = expanded;
        let sections = bookmark_sections("", expanded, &self.vm.read(cx).graph.bookmarks);
        let count: usize = sections
            .iter()
            .map(|section| section.rows.len() + usize::from(section.title.is_some()))
            .sum();
        let remote_rows = sections.last().map_or(0, |section| section.rows.len());
        if let Some(query) = Self::bookmark_picker_query(self) {
            query.selected = None;
            query.list.reset(count);
            // Brings the header to the top so the rows it revealed are in view.
            query.list.scroll_to(ListOffset {
                item_ix: count.saturating_sub(remote_rows + 1),
                offset_in_item: px(0.),
            });
        }
        cx.notify();
    }

    /// Moving down past the last listed row opens the collapsed section, so the keyboard can browse it.
    fn expand_remote_bookmarks_past_the_end(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if list_nav_from_key(event, ListNavKeys::COMMAND_PALETTE) != Some(ListNav::Next) {
            return false;
        }
        let Some(state) = self.overlays.bookmark_picker.as_ref() else {
            return false;
        };
        let sections = bookmark_sections(
            state.query.input.text(),
            self.overlays.remote_bookmarks_expanded,
            &self.vm.read(cx).graph.bookmarks,
        );
        let collapsed = sections
            .iter()
            .any(|section| section.disclosure.is_some_and(|d| !d.expanded));
        let listed = picker_actions(&sections).len();
        let at_end = state
            .query
            .selected
            .map_or(listed == 0, |ix| ix + 1 == listed);
        if !(collapsed && at_end) {
            return false;
        }
        self.toggle_remote_bookmarks(cx);
        if let Some(query) = Self::bookmark_picker_query(self) {
            query.selected = Some(listed);
        }
        true
    }

    pub(crate) fn close_bookmark_picker(&mut self, cx: &mut Context<Self>) {
        if self.overlays.bookmark_picker.is_some() {
            LineInput::hide_for_owner(self, cx, Self::bookmark_picker_input);
            self.overlays.bookmark_picker = None;
            cx.notify();
        }
    }

    pub(super) fn filter_revset(&mut self, revset: &str, cx: &mut Context<Self>) {
        self.close_bookmark_picker(cx);
        self.apply_revset(revset, cx);
    }

    /// Selects the bookmark's exact commit where the graph shows it, so a divergent sibling is never picked; otherwise filters to its stack.
    pub(super) fn reveal_bookmark(
        &mut self,
        target: &BookmarkFilterTarget,
        cx: &mut Context<Self>,
    ) {
        self.close_bookmark_picker(cx);
        let vm = self.vm.read(cx);
        let commit_id = vm
            .repo
            .as_ref()
            .and_then(|repo| repo.log(&target.head).ok())
            .and_then(|changes| changes.into_iter().next())
            .map(|change| change.commit_id.id);
        let row = commit_id.as_ref().and_then(|commit_id| {
            vm.graph
                .changes
                .iter()
                .position(|change| &change.commit_id.id == commit_id)
        });
        match (row, commit_id) {
            (Some(ix), _) => {
                self.show_sidebar(cx);
                self.scrolls
                    .changes
                    .scroll_to_item(ix, ScrollStrategy::Center);
                self.select_change(ix, cx);
            }
            (None, selecting) => self.apply_revset_selecting(&target.revset, selecting, cx),
        }
    }

    pub(super) fn handle_bookmark_picker_key(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.expand_remote_bookmarks_past_the_end(event, cx) {
            return true;
        }
        let Some(outcome) = self.drive_picker(
            event,
            Self::bookmark_picker_query,
            Self::bookmark_picker_input,
            |view, cx| view.bookmark_picker_actions(cx),
            cx,
        ) else {
            return false;
        };
        match outcome {
            PickerOutcome::Handled => {}
            PickerOutcome::Dismiss => self.close_bookmark_picker(cx),
            PickerOutcome::Activate(target) => self.reveal_bookmark(&target, cx),
        }
        true
    }

    fn bookmark_picker_query_edited(&mut self, cx: &mut Context<Self>) {
        self.picker_query_edited(
            Self::bookmark_picker_query,
            |view, cx| view.bookmark_picker_actions(cx),
            cx,
        );
    }

    fn bookmark_picker_actions(&self, cx: &App) -> Vec<(BookmarkFilterTarget, usize)> {
        let Some(state) = self.overlays.bookmark_picker.as_ref() else {
            return Vec::new();
        };
        picker_actions(&bookmark_sections(
            state.query.input.text(),
            self.overlays.remote_bookmarks_expanded,
            &self.vm.read(cx).graph.bookmarks,
        ))
    }
}

pub(crate) fn render_bookmark_picker(
    overlays: &OverlayState,
    bookmarks: &[BookmarkInfo],
    t: &Theme,
    view: &Entity<RepoWindow>,
    ime_focus: Option<FocusHandle>,
) -> Option<AnyElement> {
    let state = overlays.bookmark_picker.as_ref()?;
    let button = overlays.bookmarks_button_bounds.get()?;
    let close_view = view.clone();
    let panel = menu_panel(
        state,
        overlays.remote_bookmarks_expanded,
        bookmarks,
        t,
        view,
        ime_focus,
    );
    Some(picker::overlay(
        "bookmark-picker-backdrop",
        button,
        panel,
        move |_: &MouseDownEvent, _, cx| {
            close_view.update(cx, |view, cx| view.close_bookmark_picker(cx));
        },
    ))
}

fn menu_panel(
    state: &BookmarkPickerState,
    remote_expanded: bool,
    bookmarks: &[BookmarkInfo],
    t: &Theme,
    view: &Entity<RepoWindow>,
    ime_focus: Option<FocusHandle>,
) -> AnyElement {
    let new_view = view.clone();
    let header = picker::header(
        "bookmark-picker-filter",
        &state.query,
        LineInput::ime_layer(
            view.clone(),
            ime_focus,
            RepoWindow::bookmark_picker_input,
            RepoWindow::bookmark_picker_query_edited,
        ),
        [picker::header_button(
            "bookmark-picker-new",
            glyph::PLUS,
            jayjay_i18n::repo::new(),
            t,
            move |_, cx| {
                new_view.update(cx, |view, cx| {
                    view.close_bookmark_picker(cx);
                    view.open_create_bookmark("@".to_owned(), cx);
                });
            },
        )],
        t,
    );

    let has_any_bookmarks = bookmarks.iter().any(|bookmark| !bookmark.is_deleted);
    let row_view = view.clone();
    let sections = bookmark_sections(state.query.input.text(), remote_expanded, bookmarks);
    picker::panel(
        "bookmark-picker-panel",
        state.width,
        header,
        picker_items(
            sections,
            state.query.selected,
            if has_any_bookmarks {
                jayjay_i18n::repo::no_matches()
            } else {
                jayjay_i18n::repo::no_bookmarks_yet()
            },
        ),
        &state.query,
        t,
        move |entry, selected, t| bookmark_row(entry, selected, t, &row_view),
    )
}

/// Fits the longest listed name in unscaled units, plus the cloud icon, gap and row insets.
fn panel_width(sections: &[PickerSection<BookmarkPickerEntry>], cx: &App) -> f32 {
    let widest = sections
        .iter()
        .flat_map(|section| &section.rows)
        .map(|entry| f32::from(ui_text_width(cx, &entry.label(), px(13.))))
        .fold(0., f32::max);
    (widest.ceil() + 56.).clamp(MIN_PANEL_WIDTH, MAX_PANEL_WIDTH)
}

pub(crate) fn local_bookmark_count(bookmarks: &[BookmarkInfo]) -> usize {
    bookmarks
        .iter()
        .filter(|bookmark| bookmark.has_local_target && !bookmark.is_deleted)
        .count()
}

pub(crate) fn bookmarks_header_button(
    count: usize,
    bounds: PanelBoundsSlot,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let button = div()
        .id(SharedString::from("bookmarks-button"))
        .debug_selector(move || format!("bookmarks-button-{count}"))
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(ui_size(6.))
        .h(px(t.scaled_control_height(26., 12.)))
        .px(ui_size(6.))
        .rounded_md()
        .text_size(ui_size(12.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(rgb(t.fg))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(t.row_alt_bg)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, _: &MouseDownEvent, window, cx| {
                view.focus_handle.focus(window, cx);
                view.open_bookmark_picker(cx);
            }),
        )
        .child(picker::opener_bounds(bounds))
        .child(icons::icon(glyph::BOOKMARK, 12., t.fg))
        .child(jayjay_i18n::repo::bookmarks());
    let mut button = picker::opener(
        button,
        |view| view.overlays.bookmark_picker.is_some(),
        RepoWindow::close_bookmark_picker,
        cx,
    );
    if count > 0 {
        button = button.child(
            div()
                .px(ui_size(5.))
                .rounded_full()
                .bg(rgb(t.toggle_inactive_bg))
                .text_size(ui_size(11.))
                .font_weight(gpui::FontWeight::NORMAL)
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(count.to_string())),
        );
    }
    button
        .child(icons::icon(glyph::CARET_DOWN, 10., t.fg_dim))
        .into_any_element()
}
