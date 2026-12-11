import JayJayCore

/// NSApp.delegate is SwiftUI's wrapper, so script commands reach the window manager here instead of casting the delegate.
@MainActor
enum ScriptingHost {
    static weak var windowManager: RepoWindowManager?

    static func launchedWindowManager() throws -> RepoWindowManager {
        guard let manager = windowManager, manager.settings.hasCompletedOnboarding, manager.openWindowAction != nil else {
            throw ScriptError(number: -1708, message: "Complete onboarding and wait for JayJay to finish launching.")
        }
        return manager
    }

    static func workspaceRoot(containing path: String) async throws -> String {
        do {
            return try await Task.detached {
                let root = enclosingWorkspaceRoot(path: path) ?? path
                _ = try JayJayRepo.open(path: root)
                return root
            }.value
        } catch {
            throw ScriptError(number: -1728, message: "Cannot open repository at \(path): \(error.friendlyDescription)")
        }
    }
}
