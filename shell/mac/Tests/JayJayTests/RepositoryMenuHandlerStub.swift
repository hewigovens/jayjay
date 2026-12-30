@testable import JayJay
import JayJayCore

@MainActor
final class RepositoryMenuHandlerStub: RepositoryMenuHandler {
    private(set) var newWorkspaceRequests = 0
    let canViewRemoteRepository = false
    let canRestoreOperation = false
    let reviewMode = ReviewMode.unavailable
    func canPerformShortcut(_: AppShortcut) -> Bool {
        false
    }

    func performShortcut(_: AppShortcut) {}
    let canGoToDefinition = false
    func goToDefinition() {}
    func showCommandPalette() {}
    func showRevsetFilter() {}
    func showBookmarkManager() {}
    func showOverview() {}
    func showNewWorkspace() {
        newWorkspaceRequests += 1
    }

    func showPullRequestImport() {}
    var operationSteps: UndoState? {
        nil
    }

    func restoreOperation() {}
    func undoOperation() {}
    func redoOperation() {}
}
