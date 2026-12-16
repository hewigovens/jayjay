import JayJayCore
import SwiftUI

@main
struct JayJayApp: App {
    @NSApplicationDelegateAdaptor private var appDelegate: AppDelegate
    @State private var settings: AppSettings
    @State private var flock: FlockModel
    @State private var repositoryStore = RepositoryStore()
    @State private var windowManager: RepoWindowManager
    @State private var notifications: NotificationManager
    private let launchScene: LaunchScene
    private let updater: SparkleUpdater

    init() {
        CommandLineInterface.runAndExitIfNeeded(arguments: CommandLine.arguments)
        // Writing to an exited child (ssh, jj) must fail with EPIPE instead of killing the app.
        signal(SIGPIPE, SIG_IGN)
        installLogFile(version: AppMetadata.compactVersionLabel)
        setPreferredLanguages(languages: Locale.preferredLanguages)
        setNumberLocale(locale: Locale.current.identifier(.bcp47))
        // With saved state consulted, SwiftUI presents the previous session's scenes instead of the launch route.
        UserDefaults.standard.register(defaults: [
            "ApplePersistenceIgnoreState": true,
            // AppKit otherwise opens a bare launch path as a document, and SwiftUI then skips the launch route's window.
            "NSTreatUnknownArgumentsAsOpen": false,
            "NSInitialToolTipDelay": 1000
        ])

        if let helpers = Bundle.main.resourceURL?.appendingPathComponent("ssh-helpers") {
            setSshHelperDirectory(path: helpers.path)
        }

        let tool = ExternalToolInvocation.parse(arguments: CommandLine.arguments)
        let initialSettings = AppSettings()
        NSWindow.allowsAutomaticWindowTabbing = initialSettings.workspaceTabs
        let flock = FlockModel()
        _flock = State(initialValue: flock)
        setDebugLogging(enabled: DebugMode.isEnabled)
        updater = SparkleUpdater(includesBetaUpdates: { initialSettings.updateChannel == .beta })
        if tool == nil, initialSettings.hasCompletedOnboarding {
            AppTelemetry.maybePing(enabled: initialSettings.sendsAnonymousStats)
        }
        let cliPath = LaunchArguments.repoPath(from: CommandLine.arguments)
        _settings = State(initialValue: initialSettings)
        let manager = RepoWindowManager(settings: initialSettings)
        _windowManager = State(initialValue: manager)
        let notificationManager = NotificationManager(
            isEnabled: { initialSettings.notificationsEnabled },
            isRepoWindowActive: { manager.isRepoWindowActive(at: $0) },
            onOpenRepo: { repoPath, targetChangeId in
                if let targetChangeId {
                    manager.showInGraph(repoPath: repoPath, headChangeId: targetChangeId, selecting: targetChangeId)
                } else {
                    manager.openRepo(repoPath)
                }
            }
        )
        _notifications = State(initialValue: notificationManager)
        manager.onRepositoryStoreClosed = { notificationManager.resetRemoteUpdates(storePath: $0) }
        launchScene = LaunchScene(
            isExternalTool: tool != nil,
            hasCompletedOnboarding: initialSettings.hasCompletedOnboarding,
            initialPath: tool == nil ? (cliPath ?? initialSettings.lastOpenedRepo) : nil
        )
        manager.pendingRepoAfterOnboarding = launchScene.onboardingNextRepo
        manager.launchScene = launchScene
        appDelegate.flock = flock
        appDelegate.notifications = notificationManager
        appDelegate.settings = initialSettings
        appDelegate.externalToolInvocation = tool
        appDelegate.openRepositoryPicker = { manager.openRepositoryPicker() }
        ScriptingHost.windowManager = manager
        appDelegate.openHandler = { manager.openRepo($0) }
        appDelegate.openLink = { manager.open($0) }
        appDelegate.showRepoSelector = { manager.showRepoList() }
        appDelegate.reopenWindows = { manager.reopen() }
        appDelegate.recentReposProvider = { initialSettings.recentRepos }
        appDelegate.prepareForTermination = { manager.prepareForTermination() }
    }

    var body: some Scene {
        OnboardingScene(launchScene: launchScene, settings: settings, windowManager: windowManager)
        RepoListScene(
            launchScene: launchScene,
            settings: settings,
            repositoryStore: repositoryStore,
            windowManager: windowManager
        )
        RepoWindowGroup(
            launchScene: launchScene,
            settings: settings,
            repositoryStore: repositoryStore,
            windowManager: windowManager,
            notifications: notifications,
            updater: updater
        )
        OverviewWindowScene(settings: settings, windowManager: windowManager)
        OpenRemoteRepositoryWindowScene(settings: settings, windowManager: windowManager)
        CloneRepositoryWindowScene(settings: settings, windowManager: windowManager)
        FileHistoryWindowScene(settings: settings, windowManager: windowManager)
        AppInfoScenes(settings: settings, updater: updater, windowManager: windowManager, flock: flock, notifications: notifications)
    }
}
