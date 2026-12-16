import AppKit
import JayJayCore

extension RepoWindowManager {
    /// Runs before SwiftUI orders the window front, so it never shows on its own first.
    func placeInTabs(_ window: NSWindow, repoPath: String) {
        // Set with the setting off too: turning it on must not let macOS mix repositories in one tab bar.
        window.tabbingIdentifier = tabbingIdentifier(for: repoPath)
        guard settings.workspaceTabs, let host = tabHost(for: window) else { return }
        (host.tabbedWindows?.last ?? host).addTabbedWindow(window, ordered: .above)
        // SwiftUI does not make the window key while the app is in the background, which would leave its tab unselected.
        host.tabGroup?.selectedWindow = window
    }

    /// A workspace just created over SSH is in no open window's list yet.
    func openNewWorkspace(_ path: String, from creator: String) {
        newWorkspaceTabGroups[normalizedRepositoryPath(path: path)] = repoWindow(at: creator)?.tabbingIdentifier
        openRepo(path)
    }

    private func tabbingIdentifier(for repoPath: String) -> NSWindow.TabbingIdentifier {
        let path = normalizedRepositoryPath(path: repoPath)
        let creatorGroup = newWorkspaceTabGroups.removeValue(forKey: path)
        if let group = workspacePrimaryRoot(path: repoPath) ?? creatorGroup {
            return group
        }
        let sibling = registeredRepos.values.first { registration in
            registration.viewModel?.workspaces.contains { $0.isPathResolved && normalizedRepositoryPath(path: $0.path) == path } == true
        }
        return sibling.flatMap { repoWindow(at: $0.path) }?.tabbingIdentifier ?? path
    }

    /// A minimized window is no host: the new tab would open out of sight.
    private func tabHost(for window: NSWindow) -> NSWindow? {
        NSApp.orderedWindows.first {
            $0 !== window && $0.isVisible && $0.identifier?.rawValue == AppWindows.repo && $0.tabbingIdentifier == window.tabbingIdentifier
        }
    }

    func newTabMenu(for window: NSWindow) -> NSMenu? {
        guard let path = window.representedURL?.repositoryLocationPath, let viewModel = registeredViewModel(at: path) else { return nil }
        let menu = NSMenu()
        menu.items = viewModel.workspaces
            .filter { $0.isPathResolved && repoWindow(at: $0.path) == nil }
            .map { workspace in
                ClosureMenuItem(workspace.name, systemImage: "folder") { [weak self] in self?.openRepo(workspace.path) }
            }
        if !menu.items.isEmpty {
            menu.addItem(.separator())
        }
        menu.addItem(ClosureMenuItem(Localized.Menu.newWorkspaceEllipsis, systemImage: "plus.rectangle.on.folder") {
            ActiveRepoTracker.shared.handler(at: path)?.showNewWorkspace()
        })
        return menu
    }
}
