use std::cell::Cell;
use std::time::Duration;

use gpui::{AppContext, Context, Entity, Focusable, ScrollHandle, Task, Window};
use jayjay_i18n::settings;

use super::super::SettingsView;
use super::{SettingsDestination, SettingsItem};
use crate::ui::text_area::{TextArea, TextAreaUpdated};

const REVEAL_DURATION: Duration = Duration::from_millis(1500);

pub(crate) struct SettingsSearch {
    pub(crate) query: Entity<TextArea>,
    pub(crate) list_scroll: ScrollHandle,
    opened: Option<SettingsItem>,
    revealed: Option<SettingsItem>,
    pending_scroll: Cell<bool>,
    reveal_timer: Option<Task<()>>,
}

impl SettingsSearch {
    pub(crate) fn new(cx: &mut Context<SettingsView>) -> Self {
        let query = cx.new(|cx| {
            TextArea::new("", settings::search(), false, 28., cx)
                .leading_inset(26.)
                .tab_stop(true)
        });
        cx.subscribe(&query, |view, _, _: &TextAreaUpdated, cx| {
            view.search.opened = None;
            cx.notify();
        })
        .detach();
        Self {
            query,
            list_scroll: ScrollHandle::new(),
            opened: None,
            revealed: None,
            pending_scroll: Cell::new(false),
            reveal_timer: None,
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<SettingsView>) {
        self.query.focus_handle(cx).focus(window, cx);
    }

    pub(crate) fn is_focused(&self, window: &Window, cx: &Context<SettingsView>) -> bool {
        self.query.focus_handle(cx).is_focused(window)
    }

    pub(super) fn is_revealed(&self, item: SettingsItem) -> bool {
        self.revealed == Some(item)
    }

    pub(super) fn take_pending_scroll(&self) -> bool {
        self.pending_scroll.take()
    }

    fn reveal(&mut self, item: Option<SettingsItem>, cx: &mut Context<SettingsView>) {
        self.revealed = item;
        self.pending_scroll.set(item.is_some());
        self.reveal_timer = item.map(|_| {
            cx.spawn(async move |view, cx| {
                cx.background_executor().timer(REVEAL_DURATION).await;
                let _ = view.update(cx, |view, cx| {
                    view.search.revealed = None;
                    cx.notify();
                });
            })
        });
    }
}

impl SettingsView {
    pub(crate) fn destinations(&self, cx: &Context<Self>) -> Vec<SettingsDestination> {
        SettingsDestination::matching(&self.search.query.read(cx).text())
    }

    pub(crate) fn current_destination(&self) -> SettingsDestination {
        self.search
            .opened
            .filter(|item| item.section() == self.section)
            .map_or(
                SettingsDestination::Section(self.section),
                SettingsDestination::Item,
            )
    }

    pub(crate) fn open_destination(
        &mut self,
        destination: SettingsDestination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_section(destination.section(), window, cx);
        self.search.opened = destination.item();
        self.search.reveal(destination.item(), cx);
        cx.notify();
    }

    /// Without a listed selection, the first row is opened, or the last when moving up.
    pub(crate) fn open_offset(
        &mut self,
        offset: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let destinations = self.destinations(cx);
        let current = self.current_destination();
        let next = match destinations.iter().position(|row| *row == current) {
            Some(index) => index.checked_add_signed(offset),
            None if offset < 0 => destinations.len().checked_sub(1),
            None => Some(0),
        };
        if let Some(index) = next
            && let Some(destination) = destinations.get(index)
        {
            self.search.list_scroll.scroll_to_item(index);
            self.open_destination(*destination, window, cx);
        }
    }

    /// Returns whether a query was cleared.
    pub(crate) fn clear_search(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        let clears =
            self.search.is_focused(window, cx) && !self.search.query.read(cx).text().is_empty();
        if clears {
            self.search.query.update(cx, |query, cx| query.clear(cx));
        }
        clears
    }
}
