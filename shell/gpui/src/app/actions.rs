use super::shortcut_action::ShortcutAction;
use gpui::actions;
use jayjay_core::shortcuts::{EffectiveBindings, KeyPlatform};

actions!(
    jayjay,
    [
        OpenSettings,
        OpenAbout,
        CloseWindow,
        Dismiss,
        Refresh,
        OpenRepository,
        OpenSshRepository,
        CloneRepository,
        OpenCommandPalette,
        OpenKeyboardShortcuts,
        OpenFind,
        GoToDefinition,
        GoBackFromDefinition,
        CopyDiffSelection,
        OpenUserGuide,
        OpenJujutsuDocumentation,
        ReportIssue,
        SendFeedback,
        RevealLogs,
        OpenBookmarkManager,
        OpenOverview,
        ToggleOperationLog,
        RestoreSelectedOperation,
        UndoOperation,
        RedoOperation,
        FilterByRevset,
        OpenRepoInEditor,
        OpenRepoInTerminal,
        ShowRepoInFileManager,
        OpenRemoteRepository,
        GitFetchOrigin,
        GitPushDefault,
        ForgetStaleBookmarks,
        ReconnectSsh,
        ToggleSideBySideDiff,
        ToggleIgnoreWhitespace,
        ToggleHideGitLfsFiles,
        ToggleTreeFileList,
        ToggleReviewMode,
        ToggleSidebar,
        ToggleStatusBar,
        ZoomIn,
        ZoomOut,
        ResetZoom,
        ClearRecentRepositories,
        Quit,
        SaveNoteComposer,
        SubmitStackedPr,
        NewWorkspace,
        NewWorkspaceFromPullRequest,
        DiffEditExpandAll,
        DiffEditCollapseAll,
        SaveFileEditor,
        MergeUseLeftHunk,
        MergeUseRightHunk,
        MergePreviousHunk,
        OpenOverviewFilter,
        RebaseOntoTrunk,
        OpenBisect,
        NewChange,
        EditChange,
        DescribeChange,
        SquashChange,
        NewBookmark,
        ShowEvolution,
        AbandonChange,
        NextRepoTab,
        PreviousRepoTab,
        ReopenClosedRepoTab,
        MergeNextHunk
    ]
);

#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = jayjay, no_json)]
pub struct OpenRecentRepository {
    pub(crate) path: String,
}

#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = jayjay, no_json)]
pub struct ActivateRepoTab {
    pub(crate) index: usize,
}

/// How the Keyboard Shortcuts window writes the nine `ActivateRepoTab` chords.
pub(crate) fn repo_tab_digit_keys() -> String {
    if cfg!(target_os = "macos") {
        "⌘1…9".to_owned()
    } else {
        "Alt+1…9".to_owned()
    }
}

fn repo_tab_bindings() -> Vec<gpui::KeyBinding> {
    const CONTEXT: Option<&str> = Some("RepoTabs");
    let (reopen, digits) = if cfg!(target_os = "macos") {
        (
            "cmd-shift-t",
            [
                "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
            ],
        )
    } else {
        (
            "ctrl-shift-t",
            [
                "alt-1", "alt-2", "alt-3", "alt-4", "alt-5", "alt-6", "alt-7", "alt-8", "alt-9",
            ],
        )
    };
    let mut bindings = vec![
        gpui::KeyBinding::new("ctrl-tab", NextRepoTab, CONTEXT),
        gpui::KeyBinding::new("ctrl-shift-tab", PreviousRepoTab, CONTEXT),
        gpui::KeyBinding::new(reopen, ReopenClosedRepoTab, CONTEXT),
    ];
    bindings.extend(
        digits
            .into_iter()
            .enumerate()
            .map(|(index, chord)| gpui::KeyBinding::new(chord, ActivateRepoTab { index }, CONTEXT)),
    );
    bindings
}

pub fn app_key_bindings(
    overrides: &jayjay_core::shortcuts::ShortcutOverrides,
    cx: &gpui::App,
) -> Vec<gpui::KeyBinding> {
    let mut bindings = Vec::new();
    for entry in EffectiveBindings::resolve(overrides, KeyPlatform::current()).entries() {
        if let Some(action) = entry.command.gpui_action() {
            for chord in entry.chords() {
                bindings.push(
                    gpui::KeyBinding::load(
                        &chord.to_string(),
                        action.boxed_clone(),
                        entry.command.key_context().map(|context| {
                            gpui::KeyBindingContextPredicate::parse(context)
                                .expect("shell key context")
                                .into()
                        }),
                        false,
                        None,
                        cx,
                    )
                    .expect("registry chord"),
                );
            }
        }
    }
    bindings.push(gpui::KeyBinding::new("escape", Dismiss, None));
    bindings.extend(repo_tab_bindings());
    bindings.push(gpui::KeyBinding::new(
        if cfg!(target_os = "macos") {
            "cmd-["
        } else {
            "alt-left"
        },
        GoBackFromDefinition,
        Some("RepoWindow"),
    ));
    bindings.push(gpui::KeyBinding::new(
        "enter",
        SubmitStackedPr,
        Some("StackedPrPanel && !StackedPrInput"),
    ));
    bindings.extend(crate::ui::text_area::key_bindings(crate::platform::MOD_KEY));
    bindings
}
