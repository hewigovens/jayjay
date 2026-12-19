import JayJayCore
import SwiftUI

extension RepoContentView {
    @ToolbarContentBuilder
    var toolbarContent: some ToolbarContent {
        ToolbarItem(placement: .navigation) {
            ToolbarCollapse(reveal: sidebarReveal, trailingOrigin: sidebarShownWidth + PaneLayout.dividerWidth + 14) {
                let title = settings.sidebarHidden ? Localized.Menu.showSidebar : Localized.Menu.hideSidebar
                toolbarButton(
                    .sidebarToggle,
                    help: AppShortcut.toggleSidebar.help(title),
                    action: { settings.sidebarHidden.toggle() },
                    label: { Label(title, systemImage: "sidebar.leading") }
                )
                .accessibilityIdentifier(AID.Toolbar.sidebarToggle)
            } collapsing: {
                HStack(spacing: 0) {
                    toolbarButton(
                        .refresh,
                        help: viewModel.refreshMode.help,
                        action: { viewModel.runRefresh() },
                        label: {
                            RefreshSpinner(
                                animating: (viewModel.isRefreshingInFlight && !viewModel.isRefreshingSilently) || isSwitchingWorkspace
                            )
                            .overlay(alignment: .topTrailing) {
                                if viewModel.refreshMode.showsBadge {
                                    ToolbarBadge().accessibilityIdentifier(AID.Toolbar.staleBadge)
                                }
                            }
                        }
                    )
                    syncButton(.pull, inFlight: viewModel.isPullingInFlight, status: pullStatus, badged: showsRemoteUpdates) {
                        if viewModel.isPullingInFlight {
                            viewModel.cancelPull()
                        } else {
                            viewModel.gitFetch()
                        }
                    }
                    syncButton(.push, inFlight: viewModel.isPushingInFlight) {
                        if viewModel.isPushingInFlight {
                            viewModel.cancelPush()
                        } else {
                            viewModel.gitPush(bookmark: "")
                        }
                    }
                }
            } trailing: {
                repositoryTitle
            }
            .accessibilityElement(children: .contain)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { toolbarRoom.leadingItemWidth = $0 }
        }
        .sharedBackgroundVisibility(.hidden)

        ToolbarItem(placement: .principal) {
            RevsetBar(
                actions: viewModel,
                bookmarks: viewModel.bookmarks,
                workspaces: viewModel.workspaces.map(\.name),
                vocabulary: viewModel.revsetVocabulary,
                editRequest: revsetEditRequest,
                room: toolbarRoom,
                pane: operationLog
            )
        }
        .sharedBackgroundVisibility(.hidden)

        ToolbarSpacer(.flexible)

        ToolbarItemGroup(placement: .primaryAction) {
            appButton(.editor, app: settings.externalEditor.title, glyph: settings.externalEditor.toolbarGlyph) {
                settings.openInEditor(filePath: ".", repoPath: viewModel.repoPath)
            }
            appButton(.terminal, app: settings.terminal.title, glyph: settings.terminal.toolbarGlyph) {
                settings.openInTerminal(at: viewModel.repoPath)
            }
        }

        if toolbarRoom.seatsInspectorTabs {
            ToolbarItem(placement: .primaryAction) {
                OperationLogToolbarSlot(reveal: operationLog, room: toolbarRoom) {
                    inspectorTabControl
                } toggle: {
                    inspectorToggle
                }
            }
            .sharedBackgroundVisibility(.hidden)
        } else {
            ToolbarItem(placement: .primaryAction) {
                inspectorToggle
            }
            .sharedBackgroundVisibility(.hidden)
        }
    }

    private var inspectorToggle: some View {
        let title = showsOperationLog ? Localized.Menu.hideOperationLog : Localized.Menu.showOperationLog
        return toolbarButton(
            .operationLog,
            help: AppShortcut.operationLog.help(title),
            action: { showsOperationLog.toggle() },
            label: { Label(title, systemImage: "clock.arrow.circlepath") }
        )
        .accessibilityIdentifier(AID.Toolbar.operationLog)
        .padding(.horizontal, 1)
        .glassEffect(.regular.interactive(), in: .capsule)
    }

    private func appButton(
        _ stop: KeyboardFocusStop,
        app: String,
        glyph: ToolbarAppMark.Glyph,
        action: @escaping () -> Void
    ) -> some View {
        let title = Localized.Menu.openIn(app: app)
        return toolbarButton(stop, help: title, action: action) {
            Label { Text(title) } icon: { ToolbarAppMark(glyph: glyph) }
        }
        .disabled(viewModel.repo.isRemote())
    }

    /// The label carries the Tab stop so the focus ring draws inside the toolbar item.
    private func toolbarButton(
        _ stop: KeyboardFocusStop,
        help: String,
        available: Bool = true,
        action: @escaping () -> Void,
        @ViewBuilder label: () -> some View
    ) -> some View {
        Button(action: action) {
            label().keyboardFocusStop(stop, isAvailable: available, action: action)
        }
        .help(help)
    }

    private var showsRemoteUpdates: Bool {
        settings.checksRemoteUpdates && !viewModel.remoteUpdates.isEmpty && !viewModel.isPullingInFlight
    }

    private var pullStatus: [String] {
        var lines: [String] = []
        if showsRemoteUpdates {
            lines.append(Localized.Repo.changedOnRemote(bookmarks: viewModel.remoteUpdates.joined(separator: ", ")))
        }
        if let lastFetchedAt = viewModel.lastFetchedAt {
            lines.append(Localized.Repo.lastFetched(when: Date.relativeLabel(millis: lastFetchedAt)))
        }
        return lines
    }

    private func syncButton(
        _ direction: SyncArrowIndicator.Direction,
        inFlight: Bool,
        status: [String] = [],
        badged: Bool = false,
        toggle: @escaping () -> Void
    ) -> some View {
        let server = viewModel.repo.isReadOnly()
        let disabled = server && direction == .push
        let help = server
            ? (disabled ? Localized.Repo.serverBrowser : Localized.Repo.refreshFromServer)
            : (inFlight ? Localized.Repo.cancelDirection(direction: direction.label) : ([direction.help] + status).joined(separator: "\n"))
        return toolbarButton(
            direction.focusStop,
            help: help,
            available: !disabled,
            action: toggle,
            label: {
                SyncArrowIndicator(direction: direction, animating: inFlight)
                    .overlay(alignment: .topTrailing) {
                        if badged {
                            ToolbarBadge()
                        }
                    }
            }
        )
        .accessibilityValue(status.joined(separator: ", "))
        .disabled(disabled || (!viewModel.sshConnected && !inFlight))
        .help(help)
        .accessibilityIdentifier(direction.accessibilityIdentifier)
    }

    private var repositoryTitle: some View {
        RepoTitlePicker(
            repoPath: viewModel.repoPath,
            repositoryName: viewModel.repositoryName,
            currentWorkspaceName: viewModel.currentWorkspaceName,
            workspaces: viewModel.workspaces,
            onEditAlias: viewModel.repo.canEditRepositoryAlias() ? {
                aliasDraft = viewModel.repositoryAlias ?? ""
                modal = .editAlias
            } : nil,
            onFilterWorkspace: { workspace in
                viewModel.filterByWorkspace(name: workspace.name)
            },
            onPickWorkspace: { workspace, alternate in
                guard workspace.isPathResolved else { return }
                windowManager.pickWorkspace(from: viewModel, at: workspace.path, alternate: alternate, changePath: onSwitchWorkspace)
            },
            onOpenWorkspaceInNewWindow: { workspace in
                guard workspace.isPathResolved else { return }
                windowManager.openRepo(workspace.path)
            },
            onForget: { workspace in
                removeWorkspace(workspace, deleteFromDisk: false)
            },
            onForgetDelete: { workspace in
                guard workspace.isPathResolved else { return }
                requestWorkspaceDelete(workspace)
            },
            onCreateWorkspace: { modal = .workspaceCreate },
            onOpenOverview: { windowManager.openOverview(for: viewModel.repoPath) }
        )
    }
}

private struct ToolbarBadge: View {
    var body: some View {
        Circle().fill(.orange).frame(width: 7, height: 7).offset(x: 3, y: -3)
    }
}

private extension SyncArrowIndicator.Direction {
    var help: String {
        switch self {
            case .pull: Localized.Repo.gitPullFetchRebase
            case .push: Localized.Repo.gitPush
        }
    }

    var accessibilityIdentifier: String {
        switch self {
            case .pull: AID.Toolbar.pull
            case .push: AID.Toolbar.push
        }
    }

    var focusStop: KeyboardFocusStop {
        switch self {
            case .pull: .pull
            case .push: .push
        }
    }
}
