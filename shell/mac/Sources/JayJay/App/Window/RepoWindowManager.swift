import AppKit
import JayJayCore
import SwiftUI

@MainActor
@Observable
final class RepoWindowManager {
    struct WorkspaceKey: Hashable {
        let repositoryStorePath: String
        let name: String
    }

    struct RegisteredRepo {
        weak var viewModel: RepoViewModel?
        let path: String
        let workspace: WorkspaceKey
    }

    private(set) var openRepoPaths: [String] = []
    var cloneRepositoryGeneration = 0
    var openRemoteRepositoryGeneration = 0
    let settings: AppSettings
    private(set) var openWindowAction: ((_ id: String, _ value: String?) -> Void)?
    private var dismissWindowAction: ((_ id: String) -> Void)?
    var onRepositoryStoreClosed: ((String) -> Void)?
    var pendingRepoAfterOnboarding: String?
    /// SwiftUI's launch presentation is only a hint; applied once the first scene registers its window actions.
    var launchScene: LaunchScene?
    private(set) var registeredRepos: [ObjectIdentifier: RegisteredRepo] = [:]
    let registrationWaiters = RegistrationWaiters()
    private var removalCountsByRepoPath: [String: Int] = [:]
    private var removalCountsByWorkspace: [WorkspaceKey: Int] = [:]
    private var pendingReveals: [String: (headChangeId: String, rev: String)] = [:]
    var newWorkspaceTabGroups: [String: NSWindow.TabbingIdentifier] = [:]
    var overviewWindows: [String: OverviewRegistration] = [:]
    let workspaceDrafts = WorkspaceDraftStore()

    init(settings: AppSettings) {
        self.settings = settings
    }

    func setWindowActions(
        presenting sceneID: String,
        openWindow: @escaping (_ id: String, _ value: String?) -> Void,
        dismissWindow: @escaping (_ id: String) -> Void
    ) {
        openWindowAction = openWindow
        dismissWindowAction = dismissWindow
        refreshOpenRepoPaths()
        guard let launchScene else { return }
        self.launchScene = nil
        if !launchScene.isPresented(by: sceneID) {
            DispatchQueue.main.async { [weak self] in self?.apply(launchScene) }
        }
    }

    /// Present the routed scene before dismissing the one SwiftUI chose: the window actions belong to that scene and die with it.
    private func apply(_ scene: LaunchScene) {
        switch scene {
            case .externalTool:
                [AppWindows.onboarding, AppWindows.repoList, AppWindows.repo].forEach { dismissWindowAction?($0) }
            case .onboarding:
                showOnboarding()
                dismissWindowAction?(AppWindows.repoList)
                dismissWindowAction?(AppWindows.repo)
            case let .repo(path):
                openRepo(path)
                dismissWindowAction?(AppWindows.onboarding)
                dismissWindowAction?(AppWindows.repoList)
            case .repoList:
                showRepoList()
                dismissWindowAction?(AppWindows.onboarding)
                dismissWindowAction?(AppWindows.repo)
        }
    }

    /// Deferred behind any pending launch route: the window actions belong to the empty window and die with it.
    func emptyRepoWindowDidAppear() {
        DispatchQueue.main.async { [weak self] in self?.dismissWindowAction?(AppWindows.repo) }
    }

    func showRepoList() {
        guard settings.hasCompletedOnboarding else {
            showOnboarding()
            return
        }
        presentWindow(AppWindows.repoList)
    }

    func presentWindow(_ id: String) {
        openWindowAction?(id, nil)
        activateWindow(identified: id) // openWindow alone leaves a miniaturized window in the Dock.
    }

    func reopen() {
        let windows = liveWindows
        guard !windows.contains(where: \.isVisible) else { return }
        if let window = windows.first(where: \.isMiniaturized) {
            activate(window)
        } else {
            showRepoList()
        }
    }

    func finishOnboarding() {
        settings.hasCompletedOnboarding = true
        AppTelemetry.maybePing(enabled: settings.sendsAnonymousStats)
        if let path = pendingRepoAfterOnboarding {
            pendingRepoAfterOnboarding = nil
            openRepo(path)
        } else {
            showRepoList()
        }
        dismissWindowAction?(AppWindows.onboarding)
    }

    private func showOnboarding() {
        presentWindow(AppWindows.onboarding)
    }

    private func hideRepoList() {
        dismissWindowAction?(AppWindows.repoList)
    }

    private func activateWindow(identified id: String) {
        if let window = liveWindows.first(where: { $0.identifier?.rawValue == id }) {
            activate(window)
        }
    }

    /// A closed window can linger in NSApp.windows until SwiftUI releases it; activating one would resurrect a shut-down repository.
    var liveWindows: [NSWindow] {
        NSApp.windows.filter { $0.isVisible || $0.isMiniaturized }
    }

    var liveRepoWindows: [NSWindow] {
        let overviews = Set(overviewWindows.values.compactMap { $0.window.map(ObjectIdentifier.init) })
        return liveWindows.filter { !overviews.contains(ObjectIdentifier($0)) }
    }

    func repoWindowWillClose(at path: String) {
        let normalizedPath = normalizedRepositoryPath(path: path)
        compactRegistrations()
        let closing = registeredRepos.filter {
            $0.value.path == normalizedPath || $0.value.viewModel?.switchTarget == normalizedPath
        }
        for registration in closing.values {
            registration.viewModel?.windowWillClose()
        }
        registeredRepos = registeredRepos.filter { !closing.keys.contains($0.key) }
        notifyClosedStores(removed: Array(closing.values))
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            refreshOpenRepoPaths()
            if openRepoPaths.isEmpty {
                showRepoList()
            }
        }
    }

    func prepareForTermination() {
        compactRegistrations()
        registeredRepos.values.compactMap(\.viewModel).forEach { $0.prepareForTermination() }
    }

    func reloadReviewState() {
        compactRegistrations()
        registeredRepos.values.compactMap(\.viewModel).forEach { $0.reviewStore.applyExternalReset() }
    }

    func repoWindowDidAppear() {
        hideRepoList()
        refreshOpenRepoPaths()
    }

    func refreshOpenRepoPaths() {
        var seen = Set<String>()
        openRepoPaths = liveRepoWindows.compactMap { window in
            guard let path = window.representedURL?.standardizedRepositoryLocationPath,
                  seen.insert(path).inserted
            else { return nil }
            return path
        }
    }

    @discardableResult
    func activateRepo(_ path: String) -> Bool {
        let standardizedPath = path.standardizedRepositoryLocation
        if activateRepoWindow(matching: standardizedPath) {
            return true
        }
        let normalizedPath = normalizedRepositoryPath(path: path)
        return normalizedPath != standardizedPath && activateRepoWindow(matching: normalizedPath)
    }

    func closeRepoWindow(at path: String) {
        repoWindows(at: [normalizedRepositoryPath(path: path)]).forEach { $0.close() }
        refreshOpenRepoPaths()
    }

    func register(_ viewModel: RepoViewModel) -> Bool {
        let path = normalizedRepositoryPath(path: viewModel.repoPath)
        let workspace = workspaceKey(for: viewModel)
        guard !isRemovingRepo(at: path), removalCountsByWorkspace[workspace] == nil else {
            registrationWaiters.resume(for: path, with: nil)
            return false
        }
        compactRegistrations()
        registeredRepos[ObjectIdentifier(viewModel)] = RegisteredRepo(
            viewModel: viewModel,
            path: path,
            workspace: workspace
        )
        registrationWaiters.resume(for: path, with: viewModel)
        return true
    }

    /// Quiesce before close: closing releases the view model and its tasks with it.
    func withWorkspaceRemoval(at path: String, _ body: @MainActor () async -> Void) async {
        guard !path.isEmpty else { return await body() }
        let normalizedPath = normalizedRepositoryPath(path: path)
        removalCountsByRepoPath[normalizedPath, default: 0] += 1
        defer {
            if let count = removalCountsByRepoPath[normalizedPath] {
                removalCountsByRepoPath[normalizedPath] = count > 1 ? count - 1 : nil
            }
        }
        compactRegistrations()
        let removing = registeredRepos.filter { $0.value.path == normalizedPath }
        for viewModel in removing.values.compactMap(\.viewModel) {
            await viewModel.prepareForRemoval()
        }
        await body()
        registeredRepos = registeredRepos.filter { $0.value.path != normalizedPath }
        notifyClosedStores(removed: Array(removing.values))
        closeRepoWindow(at: path)
        closeOverviewWindows(at: [normalizedPath])
    }

    /// Keep windows quiesced but visible until the forget succeeds, then drop the path from recents and close every window on it.
    func withWorkspaceRemoval(
        _ workspace: WorkspaceInfo,
        repositoryStorePath: String,
        _ body: @MainActor () async -> Bool
    ) async {
        let key = WorkspaceKey(repositoryStorePath: repositoryStorePath, name: workspace.name)
        let normalizedPath = workspace.path.isEmpty ? nil : normalizedRepositoryPath(path: workspace.path)
        incrementRemovalCount(for: key, path: normalizedPath)
        defer { decrementRemovalCount(for: key, path: normalizedPath) }

        compactRegistrations()
        let removing = registeredRepos.filter {
            $0.value.workspace == key || $0.value.path == normalizedPath
        }
        let paths = Set(removing.values.map(\.path) + [normalizedPath].compactMap(\.self))
        let windows = repoWindows(at: paths)
        let viewModels = removing.values.compactMap(\.viewModel)
        for viewModel in viewModels {
            await viewModel.prepareForRemoval()
        }

        guard await body() else {
            viewModels.forEach { $0.resumeAfterFailedRemoval() }
            return
        }

        if let normalizedPath {
            workspaceDrafts.discard(for: normalizedPath)
        }

        if !workspace.path.isEmpty {
            settings.removeRecentRepo(workspace.path)
        }
        registeredRepos = registeredRepos.filter { !removing.keys.contains($0.key) }
        notifyClosedStores(removed: Array(removing.values))
        windows.forEach { $0.close() }
        paths.forEach(closeRepoWindow)
        closeOverviewWindows(at: paths)
    }

    private func notifyClosedStores(removed: [RegisteredRepo]) {
        guard !removed.isEmpty else { return }
        let remainingStores = Set(registeredRepos.values.map(\.workspace.repositoryStorePath))
        let closedStores = Set(removed.map(\.workspace.repositoryStorePath)).subtracting(remainingStores)
        closedStores.forEach { onRepositoryStoreClosed?($0) }
    }

    func isRemovingRepo(at path: String) -> Bool {
        removalCountsByRepoPath[normalizedRepositoryPath(path: path)] != nil
    }

    func compactRegistrations() {
        registeredRepos = registeredRepos.filter { $0.value.viewModel != nil }
    }

    private func workspaceKey(for viewModel: RepoViewModel) -> WorkspaceKey {
        WorkspaceKey(
            repositoryStorePath: viewModel.repo.repositoryStorePath(),
            name: viewModel.repo.workspaceName()
        )
    }

    private func incrementRemovalCount(for workspace: WorkspaceKey, path: String?) {
        removalCountsByWorkspace[workspace, default: 0] += 1
        if let path {
            removalCountsByRepoPath[path, default: 0] += 1
        }
    }

    private func decrementRemovalCount(for workspace: WorkspaceKey, path: String?) {
        if let count = removalCountsByWorkspace[workspace] {
            removalCountsByWorkspace[workspace] = count > 1 ? count - 1 : nil
        }
        if let path, let count = removalCountsByRepoPath[path] {
            removalCountsByRepoPath[path] = count > 1 ? count - 1 : nil
        }
    }

    func repoWindow(at path: String) -> NSWindow? {
        repoWindows(at: [normalizedRepositoryPath(path: path)]).first
    }

    func isRepoWindowActive(at path: String) -> Bool {
        guard NSApp.isActive, let window = repoWindow(at: path) else { return false }
        return window.isKeyWindow || NSApp.keyWindow?.sheetParent === window
    }

    private func repoWindows(at paths: Set<String>) -> [NSWindow] {
        liveRepoWindows.filter {
            guard let path = $0.representedURL?.repositoryLocationPath else { return false }
            return paths.contains(normalizedRepositoryPath(path: path))
        }
    }

    private func activateRepoWindow(matching path: String) -> Bool {
        guard let window = liveRepoWindows.first(where: {
            $0.representedURL?.standardizedRepositoryLocationPath == path
        }) else { return false }
        activate(window)
        hideRepoList()
        refreshOpenRepoPaths()
        return true
    }

    func activate(_ window: NSWindow) {
        window.deminiaturize(nil)
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func showInGraph(repoPath: String, headChangeId: String, selecting revision: String) {
        let normalizedPath = normalizedRepositoryPath(path: repoPath)
        if let viewModel = registeredViewModel(at: repoPath), activateRepo(repoPath) {
            viewModel.revealAncestors(of: headChangeId, selecting: revision)
            return
        }
        pendingReveals[normalizedPath] = (headChangeId, revision)
        openRepo(repoPath)
    }

    func registeredViewModel(at repoPath: String) -> RepoViewModel? {
        compactRegistrations()
        let path = normalizedRepositoryPath(path: repoPath)
        return registeredRepos.values.first { $0.path == path && $0.viewModel?.switchTarget == nil }?.viewModel
    }

    func takePendingReveal(for path: String) -> (headChangeId: String, rev: String)? {
        pendingReveals.removeValue(forKey: normalizedRepositoryPath(path: path))
    }

    /// Returns the workspace root whose window is opening or already open; nil when the open was refused or waits for onboarding.
    @discardableResult
    func openRepo(_ path: String) -> String? {
        let standardizedPath = path.standardizedRepositoryLocation
        let normalizedPath = enclosingWorkspaceRoot(path: standardizedPath) ?? normalizedRepositoryPath(path: standardizedPath)
        guard !isRemovingRepo(at: normalizedPath) else { return nil }
        settings.recordOpenedRepo(normalizedPath)
        guard settings.hasCompletedOnboarding else {
            pendingRepoAfterOnboarding = normalizedPath
            showOnboarding()
            return nil
        }
        if activateRepo(normalizedPath) {
            return normalizedPath
        }
        guard let openWindowAction else {
            launchScene = .repo(normalizedPath)
            return normalizedPath
        }
        openWindowAction(AppWindows.repo, normalizedPath)
        return normalizedPath
    }

    /// Shut down a model the window no longer shows: the source after a switch lands, or a destination the switch abandoned.
    func retire(_ viewModel: RepoViewModel) {
        viewModel.windowWillClose()
        registeredRepos.removeValue(forKey: ObjectIdentifier(viewModel))
    }
}
