use jayjay_i18n::{settings, telemetry};

use super::super::SettingsSection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsItem {
    Language,
    Theme,
    InterfaceFont,
    CodeFont,
    LineSpacing,
    Ligatures,
    SideBySide,
    ShowAllFileDiffs,
    SyntaxAwareDiff,
    IgnoreWhitespace,
    TreeView,
    HideReviewed,
    AutoExpand,
    HideLfs,
    ShowSubmoduleChanges,
    ConfirmAbandon,
    ConfirmWorkspaceDelete,
    ConfirmDragRebase,
    CheckRemoteUpdates,
    RepoTabs,
    Editor,
    Terminal,
    AiCommitMessage,
    JjToolConfig,
    Forges,
    Identity,
    AnonymousStats,
    DebugMode,
    ReviewMarksAndNotes,
}

impl SettingsItem {
    pub(super) const ALL: [Self; 29] = [
        Self::Language,
        Self::Theme,
        Self::InterfaceFont,
        Self::CodeFont,
        Self::LineSpacing,
        Self::Ligatures,
        Self::SideBySide,
        Self::ShowAllFileDiffs,
        Self::SyntaxAwareDiff,
        Self::IgnoreWhitespace,
        Self::TreeView,
        Self::HideReviewed,
        Self::AutoExpand,
        Self::HideLfs,
        Self::ShowSubmoduleChanges,
        Self::ConfirmAbandon,
        Self::ConfirmWorkspaceDelete,
        Self::ConfirmDragRebase,
        Self::CheckRemoteUpdates,
        Self::RepoTabs,
        Self::Editor,
        Self::Terminal,
        Self::AiCommitMessage,
        Self::JjToolConfig,
        Self::Forges,
        Self::Identity,
        Self::AnonymousStats,
        Self::DebugMode,
        Self::ReviewMarksAndNotes,
    ];

    pub(crate) fn section(self) -> SettingsSection {
        match self {
            Self::Language | Self::Theme => SettingsSection::Appearance,
            Self::InterfaceFont | Self::CodeFont | Self::LineSpacing | Self::Ligatures => {
                SettingsSection::Fonts
            }
            Self::SideBySide
            | Self::ShowAllFileDiffs
            | Self::SyntaxAwareDiff
            | Self::IgnoreWhitespace
            | Self::TreeView
            | Self::HideReviewed
            | Self::AutoExpand
            | Self::HideLfs
            | Self::ShowSubmoduleChanges => SettingsSection::Diff,
            Self::ConfirmAbandon
            | Self::ConfirmWorkspaceDelete
            | Self::ConfirmDragRebase
            | Self::CheckRemoteUpdates
            | Self::RepoTabs => SettingsSection::Workflow,
            Self::Editor
            | Self::Terminal
            | Self::AiCommitMessage
            | Self::JjToolConfig
            | Self::Forges => SettingsSection::Integrations,
            Self::Identity => SettingsSection::Jujutsu,
            Self::AnonymousStats | Self::DebugMode | Self::ReviewMarksAndNotes => {
                SettingsSection::DataPrivacy
            }
        }
    }

    pub(crate) fn title(self) -> String {
        match self {
            Self::Language => settings::language(),
            Self::Theme => settings::theme(),
            Self::InterfaceFont => settings::interface_font(),
            Self::CodeFont => settings::code_font(),
            Self::LineSpacing => settings::line_spacing(),
            Self::Ligatures => settings::ligatures(),
            Self::SideBySide => settings::side_by_side(),
            Self::ShowAllFileDiffs => settings::show_all_file_diffs(),
            Self::SyntaxAwareDiff => settings::syntax_aware_diff(),
            Self::IgnoreWhitespace => settings::ignore_whitespace(),
            Self::TreeView => settings::tree_view(),
            Self::HideReviewed => settings::hide_reviewed(),
            Self::AutoExpand => settings::auto_expand(),
            Self::HideLfs => settings::hide_lfs(),
            Self::ShowSubmoduleChanges => settings::show_submodule_changes(),
            Self::ConfirmAbandon => settings::confirm_abandon(),
            Self::ConfirmWorkspaceDelete => settings::confirm_workspace_delete(),
            Self::ConfirmDragRebase => settings::confirm_drag_rebase(),
            Self::CheckRemoteUpdates => settings::check_remote_updates(),
            Self::RepoTabs => settings::repo_tabs(),
            Self::Editor => settings::editor(),
            Self::Terminal => settings::terminal(),
            Self::AiCommitMessage => settings::ai_commit_message(),
            Self::JjToolConfig => settings::jj_tool_config(),
            Self::Forges => settings::forges(),
            Self::Identity => settings::identity(),
            Self::AnonymousStats => telemetry::opt_in(),
            Self::DebugMode => settings::debug_mode(),
            Self::ReviewMarksAndNotes => settings::review_marks_and_notes(),
        }
    }
}
