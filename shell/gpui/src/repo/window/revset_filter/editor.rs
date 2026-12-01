use super::RevsetCompletionState;
use crate::repo::window::PanelBoundsSlot;
use crate::ui::input::LineInput;
use gpui::FocusHandle;

pub(crate) struct RevsetEditorState {
    pub(crate) input: Option<LineInput>,
    pub(crate) focus: FocusHandle,
    pub(crate) edit_requested: bool,
    /// Set once the editor has held focus, so losing it afterwards cancels the edit.
    pub(crate) had_focus: bool,
    pub(crate) bar_bounds: PanelBoundsSlot,
    pub(crate) completions: Option<RevsetCompletionState>,
}
