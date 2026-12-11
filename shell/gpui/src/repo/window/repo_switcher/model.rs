use crate::repo::window::open::OpenRepoRow;
use crate::repo::window::picker::PickerQuery;

pub(crate) struct RepoSwitcherState {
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
