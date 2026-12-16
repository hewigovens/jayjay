use crate::repo::window::PanelBoundsSlot;
use crate::repo::window::open::OpenRepoRow;
use crate::repo::window::picker::PickerQuery;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RepoSwitcherScope {
    Repository,
    Workspace,
}

#[derive(Clone, Default)]
pub(crate) struct RepoSwitcherBounds {
    repository: PanelBoundsSlot,
    workspace: PanelBoundsSlot,
}

impl RepoSwitcherBounds {
    pub(crate) fn slot(&self, scope: RepoSwitcherScope) -> &PanelBoundsSlot {
        match scope {
            RepoSwitcherScope::Repository => &self.repository,
            RepoSwitcherScope::Workspace => &self.workspace,
        }
    }
}

pub(crate) struct RepoSwitcherState {
    pub(crate) scope: RepoSwitcherScope,
    pub(super) can_edit_alias: bool,
    pub(super) current: String,
    pub(super) open: Vec<OpenRepoRow>,
    pub(super) pinned: Vec<String>,
    pub(super) query: PickerQuery,
}

#[derive(Clone)]
pub(super) enum RepoSwitcherAction {
    Activate(String),
    SwitchWorkspace(String),
    Open(String),
    EditAlias,
    ShowRepositoryList,
    OpenRepository,
    CloneRepository,
}
