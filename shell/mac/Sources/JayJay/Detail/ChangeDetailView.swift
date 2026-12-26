import AppKit
import JayJayCore
import SwiftUI

struct ChangeDetailView: View {
    @Environment(\.jayjayTypography) var typography
    let repoPath: String
    let repo: JayJayRepo?
    let detail: ChangeDetail
    let actions: (any ChangeActions & DAGActions)?
    let onEditDescription: (String, String) -> Void
    let reviewStore: ReviewStore
    let diffStore: DiffStore
    var comparison: Comparison?
    var onClearCompare: (() -> Void)?
    var onReverseCompare: (() -> Void)?
    var onRevealChangeInDag: ((String) -> Void)?
    var onResolveDivergent: ((String) -> Void)?
    var divergentVersionCount = 0
    @Binding var activePane: ActivePane
    var conflictedBookmarkNames: Set<String> = []
    var evolution: EvologViewModel?
    var onInteractionStateChanged: (Bool) -> Void = { _ in }

    /// Measured by the parent, which outlives this view, so the next change knows at once how its description opens.
    let paneSize: CGSize

    var isCompareMode: Bool {
        comparison != nil
    }

    var showsReviewControls: Bool {
        detail.info.acceptsReviewMarks && !isCompareMode
    }

    var detailRevision: String {
        detail.info.selectionRevision
    }

    /// Review store key. Never detailRevision: that is a commit id for divergent changes, while GPUI and CLI/core reconciliation key review state by the change id.
    var reviewChangeId: String {
        detail.info.changeId.id
    }

    @State private var descriptionExpansion = DescriptionExpansion.preference
    @State var collapsedHeaderHeight: CGFloat?
    @State private var panelID = UUID()
    @State var descriptionMeasure = DescriptionMeasure()
    @State var fileSelection = FileSelection()
    @State var stackScrollEdge: VerticalEdge?
    @State var stackScroll = EnclosingScrollView.Handle()
    @State var stackedHeights = StackedDiffHeights()
    @State var stackPlace = ScrollPlaceKeeper()
    @State var contextMenuRequest: SelectionContextMenuRequest?
    @State var collapsedDirs: Set<String> = []
    @State var collapsedFiles: Set<String> = []
    @State var fileTreeCache = FileTreeCache()
    @State var splitRequest: SplitSheetRequest?
    @State var showFileFilter = false
    @State var fileFilter = ""
    @State var showNotedFilesOnly = false
    @State var diffStats: KeyedValue<DiffStats>?
    @State var paneMode: DetailPaneMode = .files
    @State private var fileColumnWidth: CGFloat = PaneLayout.secondaryPaneDefault
    @State var paneBeforeDiffEdit: ActivePane?
    @State var conflictedPaths: Set<String> = []
    @State var trackedGitLfsPaths: Set<String> = []
    @State var reviewedPaths: Set<String> = []
    @State var fileRollups: [String: ReviewFileRollup] = [:]
    @State var agentMarkedPaths: Set<String> = []
    // Identity-keyed and never cleared on refresh: a working-copy reload must not re-materialize every changed file to rebuild snapshots it already has.
    @State var reviewSnapshots = ReviewSnapshotCache()
    @State var reviewSnapshotRequestId: UInt64 = 0
    @State var reviewNoteStatuses: [ReviewNoteStatus] = []
    @State var reviewNotesRequestId: UInt64 = 0
    // Lives here, not in DiffSection: the diff view is rebuilt on commit-id changes, and a background snapshot mid-typing would dismiss the editor sheet.
    @State var noteEditor: ReviewNoteEditorState?
    @State var fileEditor: EditorPresentation<WorkingCopyFileEditorSession>?
    @State var conflictEditor: EditorPresentation<ConflictEditorSession>?
    @State var activeNoteCountsByPath: [String: Int] = [:]
    @State var fileStats: KeyedValue<[String: FileDiffStats]>?
    @Environment(AppSettings.self) var appSettings
    @Environment(\.colorScheme) var colorScheme
    @Environment(\.appThemes) var appThemes
    @Environment(KeyboardFocus.self) var keyboardFocus: KeyboardFocus?
    @Environment(MoveToChangeCoordinator.self) var moveCoordinator: MoveToChangeCoordinator?
    @Environment(RepoWindowManager.self) var windowManager: RepoWindowManager?

    var descriptionExpanded: Binding<Bool> {
        Binding(
            // The panel opens once the collapsed header it covers has been measured.
            get: { wantsDescriptionExpanded && (!opensDescriptionPanel || collapsedHeaderHeight != nil) },
            set: { descriptionExpansion = $0 ? .expanded : .collapsed }
        )
    }

    private var wantsDescriptionExpanded: Bool {
        switch descriptionExpansion {
            case .preference: appSettings.autoExpandDescription
            case .expanded: true
            case .collapsed: false
        }
    }

    private var opensDescriptionPanel: Bool {
        wantsDescriptionExpanded && !isCompareMode && !paneMode.isDiffEdit && descriptionOverflowsHeader
    }

    /// The height the header keeps while its description is open in a panel over the files and diff.
    var panelHeaderHeight: CGFloat? {
        opensDescriptionPanel ? collapsedHeaderHeight : nil
    }

    var visibleDiff: [DiffHunk] {
        detail.diff.filter { hunk in
            if appSettings.hideGitLfsDiffs,
               hunk.isGitLfsPlaceholder || trackedGitLfsPaths.contains(hunk.path)
            {
                return false
            }
            if !appSettings.showGitSubmoduleChanges, hunk.isSubmodulePlaceholder {
                return false
            }
            return true
        }
    }

    var fileFilterMatches: [DiffHunk] {
        guard !fileFilter.isEmpty else { return visibleDiff }
        return visibleDiff.filter { $0.path.localizedCaseInsensitiveContains(fileFilter) }
    }

    var filteredDiff: [DiffHunk] {
        var result = fileFilterMatches
        if appSettings.hideReviewedFiles, showsReviewMarks {
            result = result.filter { !reviewedPaths.contains($0.path) }
        }
        if showNotedFilesOnly, showsReviewControls {
            result = result.filter { activeNoteCountsByPath[$0.path] != nil }
        }
        return result
    }

    var hiddenGitLfsCount: Int {
        guard appSettings.hideGitLfsDiffs else { return 0 }
        return detail.diff.filter { hunk in
            hunk.isGitLfsPlaceholder || trackedGitLfsPaths.contains(hunk.path)
        }.count
    }

    var hiddenSubmoduleCount: Int {
        guard !appSettings.showGitSubmoduleChanges else { return 0 }
        return detail.diff.filter(\.isSubmodulePlaceholder).count
    }

    var hiddenDiffCount: Int {
        hiddenGitLfsCount + hiddenSubmoduleCount
    }

    @ViewBuilder
    private var detailPreview: some View {
        if let evolution, evolution.isComparing, evolution.changeId == detailRevision {
            EvolutionPreview(viewModel: evolution, filePath: fileSelection.primary)
        } else {
            previewColumn
        }
    }

    var body: some View {
        Group {
            if paneMode.isDiffEdit, !visibleDiff.isEmpty {
                DiffEditView(
                    detail: detail,
                    repo: repo,
                    diffStore: diffStore,
                    actions: actions,
                    diffStats: diffStats?.value,
                    settings: appSettings,
                    onDone: { paneMode = .files }
                )
            } else {
                VStack(spacing: 0) {
                    changeHeader
                        .zIndex(1)
                    if detail.diff.isEmpty {
                        detailPreview
                    } else {
                        ResizableSplit(
                            width: $fileColumnWidth,
                            range: PaneLayout.secondaryPaneRange(detailWidth:),
                            onEnded: { appSettings.secondaryPaneWidth = $0 },
                            dividerIdentifier: AID.FileList.columnDivider,
                            leading: {
                                fileColumn
                                    .accessibilityElement(children: .contain)
                                    .accessibilityIdentifier(AID.FileList.column)
                            },
                            trailing: {
                                detailPreview
                            }
                        )
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityIdentifier(AID.Detail.pane)
            }
        }
        .onChange(of: detail.diff.isEmpty, initial: true) { _, isEmpty in
            if isEmpty, activePane == .fileColumn {
                activePane = .dag
            }
        }
        .onAppear {
            fileColumnWidth = appSettings.secondaryPaneWidth
            resetState()
            openPendingConflictEditor()
            showRequestedFile()
        }
        // Diff edit must own j/k: the DAG's earlier-installed key monitor would otherwise consume them whenever the DAG was the active pane.
        .onChange(of: paneMode.isDiffEdit) { _, isDiffEdit in
            keyboardFocus?.isSuspended = isDiffEdit
            if isDiffEdit {
                paneBeforeDiffEdit = activePane
                activePane = .fileColumn
            } else {
                // Restore only if the user didn't click another pane while diff edit was open.
                if activePane == .fileColumn, let previous = paneBeforeDiffEdit {
                    activePane = previous
                }
                paneBeforeDiffEdit = nil
                NSApp.keyWindow?.makeFirstResponder(nil)
            }
        }
        .onChange(of: detail.info.commitId.id) { _, _ in
            resetState(preservingFileContext: detail.info.isWorkingCopy)
            openPendingConflictEditor()
            showRequestedFile()
        }
        .onChange(of: [detail.info.commitId.id, String(detail.renamesPending)]) { old, new in
            guard old.first == new.first else { return }
            resetState(preservingFileContext: true)
        }
        .onChange(of: actions?.fileRevealRequest?.id) { _, _ in
            showRequestedFile()
        }
        .onChange(of: appSettings.syntaxAwareDiff) { _, _ in
            preloadDiffs()
        }
        .onChange(of: appSettings.ignoreWhitespace) { _, _ in
            loadFileStats()
        }
        .onChange(of: appSettings.autoExpandDescription) { _, _ in
            descriptionExpansion = .preference
        }
        .onChange(of: panelHeaderHeight != nil) { _, isOpen in
            if isOpen {
                if let window = NSApp.keyWindow, window.isEditingFilterOrFind {
                    window.makeFirstResponder(nil)
                }
                keyboardFocus?.openPanel(id: panelID) { descriptionExpansion = .collapsed }
            } else {
                keyboardFocus?.closePanel(id: panelID)
            }
        }
        .onChange(of: reviewStore.resetGeneration) { _, _ in
            refreshReviewState()
        }
        .onChange(of: showsReviewMarks) { _, _ in
            refreshReviewState()
        }
        .onChange(of: filteredDiff.map(\.path)) { _, _ in
            contextMenuRequest = nil
            reconcileFileSelection()
        }
        .onChange(of: appSettings.showAllFileDiffs) { _, _ in
            reconcileFileSelection()
        }
        .onChange(of: hasRefreshSensitiveInteraction, initial: true) { _, active in
            onInteractionStateChanged(active)
        }
        .onDisappear {
            keyboardFocus?.closePanel(id: panelID)
            if paneMode.isDiffEdit {
                keyboardFocus?.isSuspended = false
            }
            onInteractionStateChanged(false)
        }
        .sheet(item: $splitRequest) { request in
            SplitSheetView(
                paths: request.paths,
                onCancel: { splitRequest = nil },
                onConfirm: { message, parallel in
                    confirmSplit(request, message: message, parallel: parallel)
                }
            )
            .frame(width: 400)
        }
        .sheet(item: $noteEditor) { editor in
            ReviewNoteSheet(
                editor: editor,
                onCancel: { noteEditor = nil },
                onSave: { body in saveReviewNote(editor: editor, body: body) }
            )
            .frame(width: 440)
        }
        .sheet(item: $fileEditor.openSession()) { editor in
            WorkingCopyFileEditorView(
                session: editor,
                onSave: { data, content, completion in
                    actions?.applyWorkingCopyFileEditor(
                        data: data,
                        content: content,
                        completion: completion
                    )
                },
                onDone: { fileEditor = nil }
            )
            .appEnvironment(appSettings)
            .frame(minWidth: 900, idealWidth: 1040, minHeight: 600, idealHeight: 720)
        }
        .sheet(item: $conflictEditor.openSession()) { editor in
            ConflictEditorView(
                session: editor,
                onSave: { data, content, completion in
                    actions?.applyConflictEditor(
                        rev: editor.target.rev,
                        data: data,
                        content: content,
                        completion: completion
                    )
                },
                onRevealParent: { parentRevision in
                    conflictEditor = nil
                    actions?.revealParent(parentRevision, of: detailRevision)
                },
                onDone: { conflictEditor = nil }
            )
            .appEnvironment(appSettings)
            .frame(minWidth: 1040, idealWidth: 1180, minHeight: 720, idealHeight: 820)
        }
    }

    private var hasRefreshSensitiveInteraction: Bool {
        splitRequest != nil
            || paneMode.isDiffEdit
            || noteEditor != nil
            || fileEditor != nil
            || conflictEditor != nil
    }

    private func confirmSplit(_ request: SplitSheetRequest, message: String, parallel: Bool) {
        actions?.split(
            rev: detailRevision, paths: request.paths,
            message: message, parallel: parallel
        )
        splitRequest = nil
        for path in request.paths {
            reviewStore.markUnreviewed(changeId: reviewChangeId, path: path)
        }
    }

    var selectedHunk: DiffHunk? {
        if let selectedPath = fileSelection.primary {
            return filteredDiff.first(where: { $0.path == selectedPath }) ?? filteredDiff.first
        }
        return filteredDiff.first
    }
}

private enum DescriptionExpansion {
    case preference, expanded, collapsed
}
