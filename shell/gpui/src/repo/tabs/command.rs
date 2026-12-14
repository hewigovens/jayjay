use gpui::EntityId;

/// What a tab's menu or the overflow list asks of the tab strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabCommand {
    Activate(EntityId),
    Close(EntityId),
    CloseOthers(EntityId),
    MoveToNewWindow(EntityId),
    OpenInTerminal(EntityId),
    ShowInFileManager(EntityId),
    EditAlias(EntityId),
}

impl TabCommand {
    pub(super) fn tab(self) -> EntityId {
        match self {
            Self::Activate(tab)
            | Self::Close(tab)
            | Self::CloseOthers(tab)
            | Self::MoveToNewWindow(tab)
            | Self::OpenInTerminal(tab)
            | Self::ShowInFileManager(tab)
            | Self::EditAlias(tab) => tab,
        }
    }
}
