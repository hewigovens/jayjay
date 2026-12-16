import AppKit
@testable import JayJay
import JayJayCore
import XCTest

@MainActor
final class WorkspaceTabsTests: XCTestCase {
    private func makeManager(workspaceTabs: Bool) throws -> RepoWindowManager {
        _ = NSApplication.shared
        let suiteName = "WorkspaceTabsTests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suiteName))
        addTeardownBlock { defaults.removePersistentDomain(forName: suiteName) }
        let settings = AppSettings(defaults: defaults)
        settings.workspaceTabs = workspaceTabs
        return RepoWindowManager(settings: settings)
    }

    private func makeRepository(workspaces: [String]) throws -> (root: String, workspaces: [String]) {
        let directory = FileManager.default.temporaryDirectory.appending(path: "jayjay-workspace-tabs-\(UUID().uuidString)")
        addTeardownBlock { try? FileManager.default.removeItem(at: directory) }
        let root = directory.appending(path: "repo")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        try initJjGitRepo(path: root.path)
        let repo = try JayJayRepo.open(path: root.path)
        let paths = try workspaces.map { name in
            let path = directory.appending(path: name).path
            _ = try repo.workspaceAdd(dest: path, name: name, rev: "")
            return path
        }
        return (root.path, paths)
    }

    private func makeWindow(at path: String) -> NSWindow {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 400, height: 200),
            styleMask: [.titled, .closable, .miniaturizable],
            backing: .buffered,
            defer: false
        )
        window.isReleasedWhenClosed = false
        window.identifier = NSUserInterfaceItemIdentifier(AppWindows.repo)
        window.represent(repoPath: path)
        addTeardownBlock { @MainActor in window.close() }
        return window
    }

    private func open(_ path: String, in manager: RepoWindowManager) -> NSWindow {
        let window = makeWindow(at: path)
        manager.placeInTabs(window, repoPath: path)
        window.orderFront(nil)
        return window
    }

    func testWorkspacesJoinTheEndOfTheirRepositorysTabsAndAreSelected() throws {
        let manager = try makeManager(workspaceTabs: true)
        let repo = try makeRepository(workspaces: ["first", "second"])
        let primary = open(repo.root, in: manager)
        let first = open(repo.workspaces[0], in: manager)
        primary.tabGroup?.selectedWindow = primary
        _ = try open(makeRepository(workspaces: []).root, in: manager)

        let second = open(repo.workspaces[1], in: manager)

        XCTAssertEqual(primary.tabbedWindows, [primary, first, second])
        XCTAssertEqual(primary.tabGroup?.selectedWindow, second)
    }

    func testAnotherRepositoryKeepsItsOwnWindow() throws {
        let manager = try makeManager(workspaceTabs: true)
        let window = try open(makeRepository(workspaces: []).root, in: manager)

        let other = try open(makeRepository(workspaces: []).root, in: manager)

        XCTAssertNil(window.tabbedWindows)
        XCTAssertNil(other.tabbedWindows)
        XCTAssertNotEqual(window.tabbingIdentifier, other.tabbingIdentifier)
    }

    func testWorkspacesStayApartWhenTabsAreOff() throws {
        let manager = try makeManager(workspaceTabs: false)
        let repo = try makeRepository(workspaces: ["first"])
        let primary = open(repo.root, in: manager)

        _ = open(repo.workspaces[0], in: manager)

        XCTAssertNil(primary.tabbedWindows)
    }

    private func register(_ root: String, in manager: RepoWindowManager) async throws {
        let repo = try JayJayRepo.open(path: root)
        let viewModel = RepoViewModel(
            path: root,
            repo: repo,
            primaryRoot: root,
            repositoryAlias: nil,
            workingCopyIsLarge: false,
            defaultRevsetPreset: repo.defaultRevsetPreset()
        )
        viewModel.refresh(selecting: "@")
        await viewModel.waitForFirstLoad()
        XCTAssertTrue(manager.register(viewModel))
        addTeardownBlock { @MainActor in viewModel.windowWillClose() }
    }

    func testNewTabMenuListsTheWorkspacesThatAreNotOpen() async throws {
        let manager = try makeManager(workspaceTabs: true)
        let repo = try makeRepository(workspaces: ["first", "second"])
        try await register(repo.root, in: manager)
        let primary = open(repo.root, in: manager)
        _ = open(repo.workspaces[0], in: manager)

        let titles = try XCTUnwrap(manager.newTabMenu(for: primary)).items.filter { !$0.isSeparatorItem }.map(\.title)

        XCTAssertEqual(titles, ["second", "New Workspace…"])
    }

    func testNewWorkspaceInTheNewTabMenuAsksItsOwnWindow() async throws {
        let manager = try makeManager(workspaceTabs: true)
        let root = try makeRepository(workspaces: []).root
        try await register(root, in: manager)
        let window = open(root, in: manager)
        let owner = RepositoryMenuHandlerStub()
        let loadedLater = RepositoryMenuHandlerStub()
        ActiveRepoTracker.shared.register(repoPath: root, settings: manager.settings, handler: owner)
        ActiveRepoTracker.shared.register(repoPath: "/tmp/loaded-later", settings: manager.settings, handler: loadedLater)

        let item = try XCTUnwrap(manager.newTabMenu(for: window)?.items.last)
        try NSApp.sendAction(XCTUnwrap(item.action), to: item.target, from: item)
        await withCheckedContinuation { done in RunLoop.main.perform(inModes: [.default]) { done.resume() } }

        XCTAssertEqual(owner.newWorkspaceRequests, 1)
        XCTAssertEqual(loadedLater.newWorkspaceRequests, 0)
    }

    func testAWorkspaceCreatedOverSSHJoinsItsCreatorsTabs() throws {
        let manager = try makeManager(workspaceTabs: true)
        let creator = open("ssh://devbox//srv/repo", in: manager)

        manager.openNewWorkspace("ssh://devbox//srv/repo-second", from: "ssh://devbox//srv/repo")
        let created = open("ssh://devbox//srv/repo-second", in: manager)

        XCTAssertEqual(creator.tabbedWindows, [creator, created])
    }

    func testPaneRevealSettlesAtOnceInAWindowThatIsNotOnScreen() {
        let reveal = PaneReveal(shown: true)

        reveal.animate(toShown: false, in: makeWindow(at: "/tmp"), animated: true)

        XCTAssertEqual(reveal.progress, 0)
    }
}
