use jayjay_core::WorkspaceInfo;

use super::model::{RepoSwitcherAction, RepoSwitcherScope, RepoSwitcherState};
use crate::app::repositories;
use crate::repo::window::open::OpenRepoRow;
use crate::repo::window::picker::{PickerRow, PickerSection, sections_by_best_match};
use crate::ui::icons::glyph;

#[derive(Clone)]
pub(super) enum RowContent {
    Workspace(WorkspaceInfo),
    Repository {
        name: String,
        path: String,
        glyph: &'static str,
        current: bool,
    },
    Action {
        label: String,
        glyph: &'static str,
    },
}

#[derive(Clone)]
pub(super) struct SwitcherRow {
    pub(super) id: String,
    search_text: String,
    pub(super) height: f32,
    pub(super) content: RowContent,
    pub(super) action: Option<RepoSwitcherAction>,
}

impl SwitcherRow {
    fn global(
        id: &str,
        search_text: String,
        label: String,
        glyph: &'static str,
        action: RepoSwitcherAction,
    ) -> Self {
        Self {
            id: id.to_owned(),
            search_text,
            height: 28.,
            content: RowContent::Action { label, glyph },
            action: Some(action),
        }
    }
}

impl PickerRow for SwitcherRow {
    type Action = RepoSwitcherAction;

    fn action(&self) -> Option<RepoSwitcherAction> {
        self.action.clone()
    }
}

pub(super) fn switcher_sections(
    state: &RepoSwitcherState,
    workspaces: &[WorkspaceInfo],
) -> Vec<PickerSection<SwitcherRow>> {
    let sections: Vec<_> = match state.scope {
        RepoSwitcherScope::Repository => [repository_section(state), global_section(state)]
            .into_iter()
            .flatten()
            .collect(),
        RepoSwitcherScope::Workspace => workspace_section(state, workspaces).into_iter().collect(),
    };
    sections_by_best_match(sections)
}

fn workspace_section(
    state: &RepoSwitcherState,
    workspaces: &[WorkspaceInfo],
) -> Option<PickerSection<SwitcherRow>> {
    let mut workspaces = workspaces.to_vec();
    workspaces.sort_by(|left, right| {
        right
            .is_current
            .cmp(&left.is_current)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    let rows = workspaces
        .into_iter()
        .map(|workspace| SwitcherRow {
            id: format!("repo-switcher-workspace-{}", workspace.name),
            search_text: format!(
                "{} {} {}",
                workspace.name,
                workspace.description,
                if workspace.is_path_resolved {
                    ""
                } else {
                    "path unavailable"
                }
            ),
            height: 46.,
            action: workspace
                .is_switch_target()
                .then(|| RepoSwitcherAction::SwitchWorkspace(workspace.path.clone())),
            content: RowContent::Workspace(workspace),
        })
        .collect();
    filtered_section(
        "repo-switcher-workspaces",
        Some(jayjay_i18n::repo::workspaces()),
        rows,
        state.query.input.text(),
    )
}

fn repository_section(state: &RepoSwitcherState) -> Option<PickerSection<SwitcherRow>> {
    let mut repository_rows = Vec::new();
    for (index, OpenRepoRow { path, name }) in state.open.iter().enumerate() {
        let current = path == &state.current;
        repository_rows.push(SwitcherRow {
            id: format!("repo-switcher-open-{index}"),
            search_text: format!("{name} {path}"),
            height: 30.,
            action: (!current).then(|| RepoSwitcherAction::Activate(path.clone())),
            content: RowContent::Repository {
                path: path.clone(),
                name: name.clone(),
                glyph: if current {
                    glyph::CHECK
                } else {
                    glyph::COLUMNS
                },
                current,
            },
        });
    }
    for (index, path) in state.pinned.iter().enumerate() {
        repository_rows.push(SwitcherRow {
            id: format!("repo-switcher-pinned-{index}"),
            search_text: format!("{} {path}", repositories::repository_name(path)),
            height: 30.,
            action: Some(RepoSwitcherAction::Open(path.clone())),
            content: RowContent::Repository {
                path: path.clone(),
                name: repositories::repository_name(path),
                glyph: glyph::PIN,
                current: false,
            },
        });
    }
    filtered_section(
        "repo-switcher-repositories",
        Some(jayjay_i18n::repo::repositories()),
        repository_rows,
        state.query.input.text(),
    )
}

fn global_section(state: &RepoSwitcherState) -> Option<PickerSection<SwitcherRow>> {
    let edit_alias = state.can_edit_alias.then(|| {
        let label = jayjay_i18n::repo::edit_alias_action();
        SwitcherRow::global(
            "repo-switcher-edit-alias",
            label.clone(),
            label,
            glyph::PENCIL,
            RepoSwitcherAction::EditAlias,
        )
    });
    let globals = edit_alias
        .into_iter()
        .chain([
            SwitcherRow::global(
                "repo-switcher-list",
                jayjay_i18n::repo::repository_list(),
                jayjay_i18n::repo::repository_list_ellipsis(),
                glyph::LIST,
                RepoSwitcherAction::ShowRepositoryList,
            ),
            SwitcherRow::global(
                "repo-switcher-open-repository",
                jayjay_i18n::repo::open_repository(),
                jayjay_i18n::menu::open_repository_ellipsis(),
                glyph::FOLDER,
                RepoSwitcherAction::OpenRepository,
            ),
            SwitcherRow::global(
                "repo-switcher-clone-repository",
                jayjay_i18n::repo::clone_repository(),
                jayjay_i18n::menu::clone_repository_ellipsis(),
                glyph::ARROW_DOWN,
                RepoSwitcherAction::CloneRepository,
            ),
        ])
        .collect();
    filtered_section(
        "repo-switcher-global",
        None,
        globals,
        state.query.input.text(),
    )
}

fn filtered_section(
    id: &'static str,
    title: Option<String>,
    rows: Vec<SwitcherRow>,
    query: &str,
) -> Option<PickerSection<SwitcherRow>> {
    PickerSection::filtered(id, title.map(Into::into), rows, query, |row| {
        row.search_text.clone()
    })
}
