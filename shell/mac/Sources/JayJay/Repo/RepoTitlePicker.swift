import AppKit
import JayJayCore
import SwiftUI

struct RepoTitlePicker: View {
    let repoPath: String
    let repositoryName: String
    let currentWorkspaceName: String?
    let workspaces: [WorkspaceInfo]
    let onEditAlias: (() -> Void)?
    let onFilterWorkspace: (WorkspaceInfo) -> Void
    let onSwitchWorkspace: (WorkspaceInfo) -> Void
    let onOpenWorkspaceInNewWindow: (WorkspaceInfo) -> Void
    let onForget: (WorkspaceInfo) -> Void
    let onForgetDelete: (WorkspaceInfo) -> Void
    let onCreateWorkspace: () -> Void
    let onOpenOverview: () -> Void

    @Environment(AppSettings.self) private var settings
    @Environment(RepositoryStore.self) private var repositoryStore
    @Environment(RepoWindowManager.self) private var windowManager
    @State private var repositoryAnchor = PickerAnchor()
    @State private var workspaceAnchor = PickerAnchor()
    @State private var panel = PickerPanel()
    @State private var openScope = Scope.repository

    private enum Scope {
        case repository
        case workspace
    }

    private var standardizedRepoPath: String {
        repoPath.standardizedRepositoryLocation
    }

    var body: some View {
        HStack(spacing: 0) {
            titleButton(.repository, name: repositoryName, showsChevron: currentWorkspaceName == nil)
                .help(Localized.Repo.switchRepository)
                .accessibilityLabel(Localized.Repo.switchRepository)
                .accessibilityIdentifier(AID.Toolbar.repositoryTitle)
            if let currentWorkspaceName {
                Text("/")
                    .foregroundStyle(.tertiary)
                    .padding(.horizontal, 2)
                titleButton(.workspace, name: currentWorkspaceName, showsChevron: true)
                    .help(Localized.Repo.switchWorkspace)
                    .accessibilityLabel(Localized.Repo.switchWorkspace)
                    .accessibilityIdentifier(AID.Toolbar.workspaceTitle)
            }
        }
        .font(.system(size: 15))
        .fixedSize()
        .onAppear(perform: refresh)
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            refresh()
        }
        .onChange(of: workspaces) {
            guard panel.isVisible else { return }
            if openScope == .workspace, currentWorkspaceName == nil {
                panel.dismiss()
            } else {
                showPanel(openScope)
            }
        }
    }

    private func titleButton(_ scope: Scope, name: String, showsChevron: Bool) -> some View {
        Button { togglePanel(scope) } label: {
            HStack(spacing: 4) {
                Text(name)
                    .fontWeight(.semibold)
                if showsChevron {
                    Image(systemName: "chevron.down")
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                }
            }
        }
        .buttonStyle(TitleButtonStyle())
        .background(PickerAnchorView(anchor: anchor(for: scope)))
    }

    private func anchor(for scope: Scope) -> PickerAnchor {
        switch scope {
            case .repository: repositoryAnchor
            case .workspace: workspaceAnchor
        }
    }

    private func refresh() {
        repositoryStore.reload()
        windowManager.refreshOpenRepoPaths()
    }

    private func togglePanel(_ scope: Scope) {
        let closesPanel = scope == openScope && (panel.isVisible || panel.wasJustDismissed)
        panel.dismiss()
        if !closesPanel {
            showPanel(scope)
        }
    }

    private func showPanel(_ scope: Scope) {
        guard let anchorView = anchor(for: scope).view else { return }
        openScope = scope
        let sections = sections(for: scope)
        let createsWorkspace = scope == .workspace || currentWorkspaceName == nil
        let root = PickerPanelRoot(
            placeholder: Localized.Repo.filter,
            actionLabel: createsWorkspace ? Localized.Repo.new : nil,
            onAction: { deferred { onCreateWorkspace() } },
            onOverview: { deferred { onOpenOverview() } },
            sections: sections,
            onDismiss: { [weak panel] in panel?.dismiss() }
        )
        panel.show(under: anchorView, size: PickerPanelRoot.idealSize(sections: sections, width: 440), content: root)
    }

    private func sections(for scope: Scope) -> [PickerSection] {
        switch scope {
            case .repository: [repositorySection, globalSection].compactMap(\.self)
            case .workspace: [workspaceSection]
        }
    }

    /// Window changes cannot run inside AppKit's event-tracking loop.
    private func deferred(_ action: @escaping @MainActor @Sendable () -> Void) {
        RunLoop.main.perform(inModes: [.default]) {
            MainActor.assumeIsolated { action() }
        }
    }

    private var sortedWorkspaces: [WorkspaceInfo] {
        workspaces.sorted {
            if $0.isCurrent != $1.isCurrent {
                return $0.isCurrent
            }
            return $0.name.localizedStandardCompare($1.name) == .orderedAscending
        }
    }

    private var workspaceSection: PickerSection {
        let rows = sortedWorkspaces.map { workspace in
            PickerRow(
                id: "ws-\(workspace.name)",
                searchText: "\(workspace.name) \(workspace.description) \(workspace.isPathResolved ? "" : "path unavailable")",
                height: 46,
                action: workspace.isCurrent || !workspace.isPathResolved ? nil : {
                    let openInNewWindow = NSApp.currentEvent?.modifierFlags.contains(.option) == true
                    deferred {
                        if openInNewWindow {
                            onOpenWorkspaceInNewWindow(workspace)
                        } else {
                            onSwitchWorkspace(workspace)
                        }
                    }
                }
            ) { _ in
                WorkspaceRowView(workspace: workspace)
            }
            .withContextMenu { workspaceContextMenu(workspace) }
        }
        return PickerSection(id: "workspaces", title: Localized.Repo.workspaces, rows: rows)
    }

    @ViewBuilder
    private func workspaceContextMenu(_ workspace: WorkspaceInfo) -> some View {
        if let path = workspace.pinnablePath {
            pinButton(path: path)
            Divider()
        }
        WorkspaceMenuItems(
            workspace: workspace,
            onFilter: {
                panel.dismiss()
                onFilterWorkspace(workspace)
            },
            onOpen: {
                panel.dismiss()
                deferred { onOpenWorkspaceInNewWindow(workspace) }
            }
        )
        if !workspace.isCurrent {
            Divider()
            Button(Localized.Repo.forget) {
                panel.dismiss()
                onForget(workspace)
            }
            if workspace.isPathResolved {
                Button(Localized.Repo.forgetDeleteFromDisk, role: .destructive) {
                    panel.dismiss()
                    onForgetDelete(workspace)
                }
            }
        }
    }

    private var repositorySection: PickerSection? {
        let open = windowManager.openRepoPaths
        let openSet = Set(open.map { normalizedRepositoryPath(path: $0) })
        let pinned = repositoryStore.paths.filter { !openSet.contains($0) }
        guard !open.isEmpty || !pinned.isEmpty else { return nil }
        let openRows = open.map { path in
            let isCurrent = path == standardizedRepoPath
            return repoRow(
                path: path,
                icon: isCurrent ? "checkmark" : "macwindow",
                iconTint: isCurrent ? Color.accentColor : .secondary,
                action: isCurrent ? nil : { deferred { windowManager.activateRepo(path) } }
            )
        }
        let pinnedRows = pinned.map { path in
            repoRow(path: path, icon: "pin.fill", iconTint: .secondary) {
                deferred { windowManager.openRepo(path) }
            }
        }
        return PickerSection(id: "repositories", title: Localized.Repo.repositories, rows: openRows + pinnedRows)
    }

    private func repoRow(path: String, icon: String, iconTint: Color, action: (() -> Void)? = nil) -> PickerRow {
        let name = windowManager.registeredViewModel(at: path)?.windowTitle ?? path.repositoryLocationURL.repositoryDisplayName
        return PickerRow(
            id: "repo-\(path)",
            searchText: "\(name) \(path)",
            action: action
        ) { _ in
            HStack(spacing: 5) {
                Image(systemName: icon)
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(iconTint)
                    .frame(width: 14)
                Text(name)
                    .font(.system(size: 13))
                    .lineLimit(1)
                Spacer(minLength: 8)
                Text(path.repositoryLocationLabel)
                    .font(.system(size: 10))
                    .foregroundStyle(.tertiary)
                    .lineLimit(1)
                    .truncationMode(.head)
                    .frame(maxWidth: 130, alignment: .trailing)
            }
            .padding(.horizontal, 14)
        }
        .withContextMenu { pinButton(path: path) }
    }

    private func pinButton(path: String) -> some View {
        let path = normalizedRepositoryPath(path: path)
        let pinned = repositoryStore.paths.contains(path)
        return Button(pinned ? Localized.Repo.unpin : Localized.Repo.pin, systemImage: pinned ? "pin.slash" : "pin") {
            panel.dismiss()
            repositoryStore.setPinned(!pinned, path: path, keepingListedIn: settings)
        }
    }

    private var globalSection: PickerSection? {
        var rows = [PickerRow]()
        if let onEditAlias {
            rows.append(actionRow(id: "edit-alias", title: Localized.Repo.editAliasAction, icon: "pencil") {
                deferred { onEditAlias() }
            })
        }
        return PickerSection(id: "global", title: nil, rows: rows + [
            actionRow(id: "repo-list", title: Localized.Repo.repositoryListEllipsis, icon: "list.bullet") {
                deferred { windowManager.showRepoList() }
            },
            actionRow(id: "open-repo", title: Localized.Menu.openRepositoryEllipsis, icon: "folder") {
                deferred { windowManager.openRepositoryPicker() }
            },
            actionRow(id: "clone-repo", title: Localized.Menu.cloneRepositoryEllipsis, icon: "square.and.arrow.down") {
                deferred { windowManager.showCloneRepository() }
            }
        ])
    }

    private func actionRow(id: String, title: String, icon: String, action: @escaping () -> Void) -> PickerRow {
        PickerRow(id: id, searchText: title, height: 28, action: action) { _ in
            HStack(spacing: 5) {
                Image(systemName: icon)
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .frame(width: 14)
                Text(title)
                    .font(.system(size: 13))
            }
            .padding(.horizontal, 14)
        }
    }
}

private struct TitleButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Label(configuration: configuration)
    }

    private struct Label: View {
        let configuration: Configuration
        @State private var hovered = false

        var body: some View {
            configuration.label
                .padding(.horizontal, 6)
                .frame(minWidth: IconButtonStyle.minimumSize, minHeight: 30, alignment: .leading)
                .background(
                    hovered || configuration.isPressed ? Color.primary.opacity(0.07) : .clear,
                    in: RoundedRectangle(cornerRadius: 6, style: .continuous)
                )
                .contentShape(Rectangle())
                .onHover { hovered = $0 }
        }
    }
}
