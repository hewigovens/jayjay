import AppKit
import JayJayCore
import SwiftUI

/// Actions the Repository menu can invoke on the active window.
@MainActor
protocol RepositoryMenuHandler: AnyObject {
    var canViewRemoteRepository: Bool { get }
    var reviewMode: ReviewMode { get }
    func canPerformShortcut(_ shortcut: AppShortcut) -> Bool
    func performShortcut(_ shortcut: AppShortcut)
    var canGoToDefinition: Bool { get }
    func goToDefinition()
    func showCommandPalette()
    func showRevsetFilter()
    func showBookmarkManager()
    func showOverview()
    func showNewWorkspace()
    func showPullRequestImport()
    var operationSteps: UndoState? { get }
    var canRestoreOperation: Bool { get }
    func restoreOperation()
    func undoOperation()
    func redoOperation()
}

/// Tracks the active repo window's path, settings, and menu handler.
/// Keeps a registry of handlers per repo path so window switching works correctly.
@MainActor
@Observable
final class ActiveRepoTracker {
    static let shared = ActiveRepoTracker()

    var repoPath: String?
    var settings: AppSettings?

    var handler: RepositoryMenuHandler? {
        guard let repoPath, !keyWindowIsOverview else { return nil }
        return handler(at: repoPath)
    }

    func handler(at repoPath: String) -> RepositoryMenuHandler? {
        handlers[repoPath]?.value
    }

    private var handlers: [String: WeakRef] = [:]
    private var keyWindowIsOverview = false
    private let overviewWindows = NSHashTable<NSWindow>.weakObjects()

    private init() {
        NotificationCenter.default.addObserver(
            forName: NSWindow.didBecomeKeyNotification,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            MainActor.assumeIsolated {
                guard let window = notification.object as? NSWindow else { return }
                if let path = window.representedURL?.repositoryLocationPath {
                    self?.repoPath = path
                    self?.keyWindowIsOverview = self?.overviewWindows.contains(window) == true
                } else if window.identifier?.rawValue == AppWindows.repoList {
                    self?.repoPath = nil
                }
            }
        }
    }

    func register(repoPath: String, settings: AppSettings, handler: RepositoryMenuHandler) {
        self.repoPath = repoPath
        self.settings = settings
        keyWindowIsOverview = false
        handlers = handlers.filter { $0.value.value != nil }
        handlers[repoPath] = WeakRef(handler)
    }

    func registerOverview(_ window: NSWindow) {
        overviewWindows.add(window)
        if window.isKeyWindow {
            keyWindowIsOverview = true
            repoPath = window.representedURL?.repositoryLocationPath ?? repoPath
        }
    }

    private struct WeakRef {
        weak var value: RepositoryMenuHandler?
        init(_ value: RepositoryMenuHandler) {
            self.value = value
        }
    }
}
