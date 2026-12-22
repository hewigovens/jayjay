import AppKit
import JayJayCore

class AppDelegate: NSObject, NSApplicationDelegate {
    func application(_ sender: NSApplication, delegateHandlesKey key: String) -> Bool {
        key == "frontRepository" || key == "scriptRepositories"
    }

    @MainActor @objc var frontRepository: ScriptRepository? {
        ScriptingHost.windowManager?.frontScriptingRepository
    }

    @MainActor @objc var scriptRepositories: [ScriptRepository] {
        ScriptingHost.windowManager?.scriptingRepositories ?? []
    }

    var openRepositoryPicker: (() -> Void)?
    var openHandler: ((String) -> Void)?
    var openLink: ((RepositoryLink) -> Void)?
    var showRepoSelector: (() -> Void)?
    var reopenWindows: (() -> Void)?
    var recentReposProvider: (() -> [String])?
    var prepareForTermination: (() -> Void)?
    var terminateAfterLastWindowClosed = false
    var externalToolInvocation: ExternalToolInvocation?
    var settings: AppSettings?
    private var dockMenuActions: [DockMenuAction] = []
    private var externalToolWindowController: ExternalToolWindowController?

    var flock: FlockModel?
    var notifications: NotificationManager?

    func applicationDidFinishLaunching(_ notification: Notification) {
        DockIcon.install(variant: UserDefaults.standard.string(forKey: DockIconView.preferenceKey))
        Task { await flock?.load() }
        Task.detached { CLIInstaller.refreshLinkIfInstalled() }
        if let invocation = externalToolInvocation {
            terminateAfterLastWindowClosed = true
            let controller = ExternalToolWindowController(
                invocation: invocation,
                settings: settings ?? AppSettings()
            )
            externalToolWindowController = controller
            controller.present()
        } else {
            notifications?.install()
        }
    }

    func applicationDidBecomeActive(_ notification: Notification) {
        if externalToolInvocation == nil, let settings, settings.hasCompletedOnboarding {
            AppTelemetry.maybePing(enabled: settings.sendsAnonymousStats)
        }
    }

    func applicationDidUpdate(_ notification: Notification) {
        guard let toolWindow = externalToolWindowController?.window else { return }
        // Suppress stray launch windows without dismissing the tool's confirmation dialogs.
        for window in NSApp.windows where window !== toolWindow
            && window.sheetParent == nil && window.parent == nil && window !== NSApp.modalWindow
            && !(window is NSPanel)
        {
            window.close()
        }
    }

    func applicationDockMenu(_ sender: NSApplication) -> NSMenu? {
        dockMenuActions.removeAll(keepingCapacity: true)
        let menu = NSMenu()
        let openItem = dockMenuItem(title: Localized.Menu.openRepositoryEllipsis) { [weak self] in
            self?.openRepositoryPicker?()
        }
        menu.addItem(openItem)
        let listItem = dockMenuItem(title: Localized.Repo.repositoryListEllipsis) { [weak self] in
            self?.showRepoSelector?()
        }
        menu.addItem(listItem)

        let repos = recentReposProvider?() ?? []
        guard !repos.isEmpty else { return menu }

        menu.addItem(.separator())
        let submenu = NSMenu(title: Localized.Onboarding.recentRepositories)
        for path in repos {
            let name = path.repositoryLocationTitle
            let item = dockMenuItem(title: name) { [weak self] in
                self?.openHandler?(path)
            }
            submenu.addItem(item)
        }
        let recentItem = NSMenuItem(title: Localized.Onboarding.recentRepositories, action: nil, keyEquivalent: "")
        recentItem.submenu = submenu
        menu.addItem(recentItem)
        return menu
    }

    private func dockMenuItem(title: String, action: @escaping () -> Void) -> NSMenuItem {
        let target = DockMenuAction(action: action)
        dockMenuActions.append(target)
        let item = NSMenuItem(title: title, action: #selector(DockMenuAction.invoke), keyEquivalent: "")
        item.target = target
        return item
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        for link in urls.compactMap(RepositoryLink.init) {
            openLink?(link)
        }
    }

    /// The reopen flag includes miniaturized windows, so inspect each window's state.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows _: Bool) -> Bool {
        reopenWindows?()
        return false
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        terminateAfterLastWindowClosed
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        prepareForTermination?()
        // In a tool session jj interprets our exit status; any exit that is not an explicit save must report the cancel code.
        if let controller = externalToolWindowController {
            Darwin.exit(controller.cancelExitCode)
        }
        if let invocation = externalToolInvocation {
            Darwin.exit(externalToolCancelExitCode(invocation: invocation))
        }
        return .terminateNow
    }
}

private final class DockMenuAction: NSObject {
    private let action: () -> Void

    init(action: @escaping () -> Void) {
        self.action = action
    }

    @objc func invoke() {
        NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.main.async(execute: action)
    }
}
