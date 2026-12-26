import JayJayCore
import JayJayDiffUI
import SwiftUI

struct RepoContentView: View {
    @Bindable var viewModel: RepoViewModel
    let isSwitchingWorkspace: Bool
    let onSwitchWorkspace: (String) -> Void
    @State var sidebarWidth: CGFloat = 360
    /// The sidebar's width on screen, which a narrow window holds below `sidebarWidth`.
    @State var sidebarShownWidth: CGFloat = 360
    @State var toolbarRoom = ToolbarRoom()
    @State var revsetEditRequest = 0
    @State var refCreateName = ""
    @State var modal: RepoModalState?
    @State var evolution: EvologViewModel?
    @State var hideEvolutionSnapshots = true
    @State var operationLogUndoing: String?
    @State var operationLogSelection: String?
    @State var sidebarReveal = PaneReveal(shown: true)
    @State var operationLog = PaneReveal(shown: UserDefaults.standard.bool(forKey: AppSettings.showsOperationLogKey))
    @State var detailInteractionActive = false
    @State var aliasDraft = ""
    @State var workspaceName = ""
    @State var workspaceNameError: String?
    @State var workspaceCreating = false
    @State var keyboardFocus = KeyboardFocus()
    @State var hasResetInitialFocus = false
    @State var diffCommands = DiffCommands()
    // @State for one stable panel per window: a plain `let` is re-evaluated on every
    // re-init (font/appearance changes), orphaning the visible panel and spawning a second.
    @State var commandPanel = CommandPalettePanel()
    @State var toast: RepoToastState?
    @State var toastDismissTask: Task<Void, Never>?
    @State var menuCoordinator = RepoMenuHandler()
    @State var moveCoordinator = MoveToChangeCoordinator()
    @Environment(AppSettings.self) var settings
    @AppStorage(AppSettings.showsStatusBarKey) var showsStatusBar = true
    @AppStorage(AppSettings.showsOperationLogKey) var showsOperationLog = false
    @AppStorage(AppSettings.operationLogWidthKey) var storedOperationLogWidth = Double(PaneLayout.operationLogDefault)
    @Environment(RepoWindowManager.self) var windowManager
    @Environment(NotificationManager.self) var notifications
    @Environment(\.openSettings) var openSettings
    @Environment(\.colorScheme) var colorScheme
    @Environment(\.accessibilityReduceMotion) var reduceMotion
    @Environment(\.appearsActive) var appearsActive

    var body: some View {
        contentLayout
            .frame(minWidth: 800, minHeight: 500)
            .environment(diffCommands)
            .environment(\.avatarRemote, viewModel.avatarRemote)
            .onAppear {
                sidebarWidth = settings.sidebarWidth
                menuCoordinator.onAction = { action in
                    switch action {
                        case let .shortcut(shortcut): performShortcut(shortcut)
                        case .goToDefinition: goToDefinition()
                        case .commandPalette: showCommandPalette()
                        case .bookmarkManager: modal = .bookmarkManager
                        case .revsetFilter: revsetEditRequest += 1
                        case .overview: windowManager.openOverview(for: viewModel.repoPath)
                        case .newWorkspace: modal = .workspaceCreate
                        case .pullRequestImport: modal = .pullRequestImport
                        case .restoreOperation: restorableOperation.map(restoreOperation)
                    }
                }
                menuCoordinator.viewModel = viewModel
                moveCoordinator.entriesProvider = { [viewModel] in viewModel.graphEntries }
                moveCoordinator.conflictedBookmarksProvider = { [viewModel] in viewModel.conflictedBookmarkNames }
                moveCoordinator.performMove = { [viewModel] payload, destination in
                    let destRev = destination.selectionRevision
                    let destLabel = DAGRebaseGesturePolicy.displayLabel(for: destination)
                    let toastMessage = payload.toastMessage(destinationLabel: destLabel)
                    switch payload {
                        case let .files(files):
                            viewModel.moveFiles(
                                from: files.sourceRev,
                                into: destRev,
                                paths: files.paths,
                                toastMessage: toastMessage
                            )
                        case let .diffSelection(selection):
                            viewModel.moveDiffSelection(
                                from: selection.sourceRev,
                                into: destRev,
                                selections: selection.selections,
                                ignoreWhitespace: selection.ignoreWhitespace,
                                toastMessage: toastMessage
                            )
                    }
                }
                ActiveRepoTracker.shared.register(
                    repoPath: viewModel.repoPath, settings: settings, handler: menuCoordinator
                )
                // Defeat AppKit auto-focus on CommitBox so j/k nav works on cold launch.
                if !hasResetInitialFocus {
                    hasResetInitialFocus = true
                    Task { @MainActor in
                        try? await Task.sleep(for: .milliseconds(50))
                        NSApp.keyWindow?.makeFirstResponder(nil)
                    }
                }
            }
            .onChange(of: availableMenuShortcuts, initial: true) { _, shortcuts in
                menuCoordinator.availableShortcuts = shortcuts
            }
            .onReceive(NotificationCenter.default.publisher(for: .diffSelectedSymbolDidChange)) { notification in
                guard let diff = notification.object as? DiffTextContainerView,
                      diff.window == nil || diff.window?.representedURL?.repositoryLocationPath == viewModel.repoPath
                else { return }
                menuCoordinator.updateSelectedSymbol(from: diff)
            }
            .onChange(of: viewModel.selectedReviewMode, initial: true) { _, mode in
                menuCoordinator.reviewMode = mode
            }
            .onChange(of: viewModel.hasWebRemote, initial: true) { _, hasWebRemote in
                menuCoordinator.canViewRemoteRepository = hasWebRemote
            }
            .onChange(of: viewModel.revset) {
                showSidebar()
            }
            .onChange(of: viewModel.dagRevealRequest?.id) {
                showSidebar()
                keyboardFocus.activePane = .dag
            }
            .onChange(of: settings.sidebarHidden, initial: true) { wasHidden, hidden in
                handleSidebarVisibilityChange(hidden: hidden, animated: wasHidden != hidden)
            }
            .modifier(RemoteUpdatesModifier(
                viewModel: viewModel,
                checksRemoteUpdates: settings.checksRemoteUpdates,
                notificationsEnabled: settings.notificationsEnabled,
                appearsActive: appearsActive,
                notifications: notifications
            ))
            .onChange(of: viewModel.workspaceVanished) { _, vanished in
                guard vanished else { return }
                let repoPath = viewModel.repoPath
                Task { @MainActor in
                    await windowManager.withWorkspaceRemoval(at: repoPath) {}
                }
            }
            .toolbar { toolbarContent }
            // The system otherwise fills the toolbar with its own background once a pane has toggled.
            .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
            .background(TitleBarDoubleClick().frame(width: 0, height: 0).allowsHitTesting(false))
            .environment(\.passesUnhandledEscape, viewModel.evolog != nil)
            .environment(keyboardFocus)
            .environment(moveCoordinator)
            .background(
                KeyDownMonitor(
                    yieldsToText: { _ in keyboardFocus.control?.ownsKeys != true },
                    swallowsUnhandledKeys: keyboardFocus.control.map { !$0.ownsKeys } ?? false,
                    handlesOwnedEscape: viewModel.evolog != nil,
                    onKeyDown: { event in
                        if keyboardFocus.handleKey(event) { return true }
                        guard event.keyCode == KeyCode.escape, showsOperationLog,
                              !detailInteractionActive, !keyboardFocus.isSuspended, viewModel.evolog != nil
                        else { return false }
                        viewModel.dismissEvolog()
                        return true
                    }
                )
                .frame(width: 0, height: 0)
                .allowsHitTesting(false)
            )
            .overlay { presentationOverlay }
            .animation(.easeOut(duration: 0.3), value: toast?.id)
            .alert(Localized.Repo.operationFailed, isPresented: isErrorPresented, presenting: viewModel.error) { _ in
                Button(Localized.Repo.ok) { viewModel.error = nil }
            } message: { message in
                Text(message)
            }
            .onChange(of: viewModel.info) { _, msg in
                guard let msg, !msg.isEmpty else { return }
                showToast(msg)
                viewModel.info = nil
            }
            .onChange(of: viewModel.actionNotice) { _, notice in
                guard let notice else { return }
                showActionNotice(notice)
                viewModel.actionNotice = nil
            }
            .onChange(of: viewModel.operationLogRequest) { _, operationId in
                guard let operationId else { return }
                viewModel.operationLogRequest = nil
                showOperationLog(undoing: operationId)
            }
            .onChange(of: viewModel.undoUnavailableReason) { _, reason in
                guard let reason else { return }
                viewModel.undoUnavailableReason = nil
                showToast(reason, action: RepoToastAction(title: Localized.Repo.operationLog) { showsOperationLog = true })
            }
            .sheet(item: $modal) { modal in
                modalView(for: modal)
            }
            .onReceive(NotificationCenter.default.publisher(for: .jjIdentitySaved)) { _ in
                viewModel.refresh(isAutoTriggered: true)
            }
            .onChange(of: viewModel.successActionSignal) {
                handleSuccessActionSignalChange()
            }
            .onChange(of: backgroundRefreshSuspended, initial: true) { _, suspended in
                viewModel.setBackgroundRefreshSuspended(suspended)
            }
            .onDisappear {
                menuCoordinator.onAction = nil
                moveCoordinator.cancelDrag()
                moveCoordinator.dismissPicker()
                viewModel.setBackgroundRefreshSuspended(false)
            }
    }

    private var availableMenuShortcuts: Set<AppShortcut> {
        availableShortcuts(among: RepositoryCommands.menuShortcuts)
    }

    private var contentLayout: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                VStack(spacing: 0) {
                    SSHReconnectBar(viewModel: viewModel)
                    if let snapshotError = viewModel.backgroundSnapshotError {
                        NoticeBar(systemImage: "exclamationmark.triangle.fill", tint: .orange, title: Localized.Repo.snapshotOutOfDate)
                            .help(snapshotError)
                            .accessibilityHint(snapshotError)
                    }
                    BisectBar(viewModel: viewModel)
                    ResizableSplit(
                        width: $sidebarWidth,
                        isLeadingHidden: settings.sidebarHidden,
                        range: PaneLayout.sidebarRange(windowWidth:),
                        onEnded: { settings.sidebarWidth = $0 },
                        dividerIdentifier: AID.Sidebar.divider,
                        leading: {
                            sidebar
                                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { sidebarShownWidth = $0 }
                        },
                        trailing: {
                            DetailView(
                                repoPath: viewModel.repoPath, repo: viewModel.repo,
                                detail: viewModel.selectedChange,
                                actions: viewModel,
                                onEditDescription: { rev, description in modal = .editDescription(rev: rev, description: description) },
                                reviewStore: viewModel.reviewStore,
                                diffStore: viewModel.diffStore,
                                comparison: viewModel.comparison,
                                onClearCompare: { viewModel.clearCompare() },
                                onReverseCompare: viewModel.canReverseCompare
                                    ? { viewModel.reverseCompare() } : nil,
                                onRevealChangeInDag: { viewModel.revealInGraph($0) },
                                onResolveDivergent: { modal = .converge(rev: $0) },
                                divergentVersionCount: viewModel.selectedChange.map { viewModel.divergentVersionCount(of: $0.info.changeId.id) } ?? 0,
                                activePane: Bindable(keyboardFocus).activePane,
                                evolution: detailInteractionActive ? nil : evolution,
                                conflictedBookmarkNames: viewModel.conflictedBookmarkNames,
                                selectionWithoutDiffCount: viewModel.comparison == nil
                                    ? viewModel.selectedChangeIds.count : 0,
                                onInteractionStateChanged: { detailInteractionActive = $0 }
                            )
                            .background(paneBackground)
                        }
                    )
                    .disabled(!viewModel.sshConnected)
                }
                TrailingPaneColumn(
                    reveal: operationLog,
                    width: Binding { toolbarRoom.operationLogWidth } set: { toolbarRoom.preferredOperationLogWidth = $0 },
                    range: { toolbarRoom.operationLogRange },
                    onResizeEnded: { _ in storedOperationLogWidth = toolbarRoom.preferredOperationLogWidth },
                    content: { inspectorPanel }
                )
                .disabled(!viewModel.sshConnected)
            }
            if showsStatusBar {
                Divider()
                statusBar
            }
        }
        .background(paneBackground)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { toolbarRoom.toolbarWidth = $0 }
        .onChange(of: restorableOperation, initial: true) { _, operation in
            menuCoordinator.canRestoreOperation = operation != nil
        }
        .onChange(of: showsOperationLog) { _, shown in
            // A second toggle can reverse the slide before the pane reaches its hidden state.
            if shown, operationLog.isShown { viewModel.dismissEvolog() }
            if !shown {
                operationLogUndoing = nil
                operationLogSelection = nil
            }
            operationLog.animate(toShown: shown, in: windowManager.repoWindow(at: viewModel.repoPath), animated: !reduceMotion)
        }
    }

    private var paneBackground: Color {
        settings.navigationBackground(colorScheme)
    }

    /// Alerts deliberately don't suspend: pausing on an error would make dismissal re-run the failing refresh.
    private var backgroundRefreshSuspended: Bool {
        modal != nil || detailInteractionActive
    }
}
