use super::PanelBoundsSlot;
use super::bookmark_picker::BookmarkPickerState;
use super::repo_switcher::{RepoSwitcherBounds, RepoSwitcherState};
use super::revset_filter::RevsetPopupState;
use crate::repo::window::context_menu::ContextMenuState;

#[derive(Default)]
pub(crate) struct OverlayState {
    pub(crate) bookmark_picker: Option<BookmarkPickerState>,
    pub(crate) remote_bookmarks_expanded: bool,
    pub(crate) repo_switcher: Option<RepoSwitcherState>,
    pub(crate) revset_popup: Option<RevsetPopupState>,
    pub(crate) context_menu: Option<ContextMenuState>,
    pub(crate) context_menu_reveal_frames: u8,
    pub(crate) bookmarks_button_bounds: PanelBoundsSlot,
    pub(crate) repo_switcher_bounds: RepoSwitcherBounds,
}

impl OverlayState {
    pub(super) fn is_open(&self) -> bool {
        self.context_menu.is_some()
            || self.bookmark_picker.is_some()
            || self.revset_popup.is_some()
            || self.repo_switcher.is_some()
    }
}
