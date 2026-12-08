import AppKit
import Foundation
import JayJayCore
import UserNotifications

@MainActor
@Observable
final class NotificationManager: NSObject, UNUserNotificationCenterDelegate {
    enum UserInfoKey {
        static let repoPath = "repoPath"
        static let targetChangeId = "targetChangeId"
    }

    static let systemSettingsURL = URL(string: "x-apple.systempreferences:com.apple.Notifications-Settings.extension")!

    private(set) var authorizationStatus: NotificationAuthorizationStatus = .notDetermined

    private let client: (any NotificationCenterClient)?
    private let isEnabled: () -> Bool
    private let isRepoWindowActive: (String) -> Bool
    private let onOpenRepo: (String, String?) -> Void
    private let activateApp: () -> Void
    private var authorizationTask: Task<Bool, Never>?
    private var remoteUpdateTrackers: [String: RemoteUpdateNotificationTracker] = [:]
    nonisolated(unsafe) private var didBecomeActiveObserver: (any NSObjectProtocol)?

    init(
        client: (any NotificationCenterClient)? = SystemNotificationCenterClient.isAvailableInCurrentProcess
            ? SystemNotificationCenterClient()
            : nil,
        isEnabled: @escaping () -> Bool,
        isRepoWindowActive: @escaping (String) -> Bool,
        onOpenRepo: @escaping (String, String?) -> Void,
        activateApp: @escaping () -> Void = { NSApp?.activate(ignoringOtherApps: true) }
    ) {
        self.client = client
        self.isEnabled = isEnabled
        self.isRepoWindowActive = isRepoWindowActive
        self.onOpenRepo = onOpenRepo
        self.activateApp = activateApp
        super.init()
    }

    deinit {
        if let observer = didBecomeActiveObserver {
            NotificationCenter.default.removeObserver(observer)
        }
    }

    func install() {
        guard let client else { return }
        client.setDelegate(self)
        if didBecomeActiveObserver == nil {
            didBecomeActiveObserver = NotificationCenter.default.addObserver(
                forName: NSApplication.didBecomeActiveNotification,
                object: nil,
                queue: .main
            ) { [weak self] _ in
                Task { @MainActor [weak self] in
                    await self?.refreshAuthorizationStatus()
                }
            }
        }
        Task { await refreshAuthorizationStatus() }
    }

    func refreshAuthorizationStatus() async {
        guard let client else { return }
        authorizationStatus = await client.authorizationStatus()
    }

    @discardableResult
    func requestAuthorizationIfNeeded() async -> Bool {
        guard let client else { return false }
        if let authorizationTask {
            return await authorizationTask.value
        }
        let task = Task { @MainActor in
            let current = await client.authorizationStatus()
            authorizationStatus = current
            switch current {
                case .authorized:
                    return true
                case .denied:
                    return false
                case .notDetermined:
                    let granted = await client.requestAuthorization(options: [.alert, .sound])
                    let updated = await client.authorizationStatus()
                    authorizationStatus = updated
                    return granted && updated == .authorized
            }
        }
        authorizationTask = task
        let granted = await task.value
        authorizationTask = nil
        return granted
    }

    @discardableResult
    func post(_ notification: AppNotification) async -> Bool {
        guard let client, isEnabled(), !isRepoWindowActive(notification.repoPath) else {
            return false
        }
        guard await requestAuthorizationIfNeeded() else {
            return false
        }
        // Re-check after awaiting authorization in case the user switched to the window.
        guard isEnabled(), !isRepoWindowActive(notification.repoPath) else {
            return false
        }

        let content = UNMutableNotificationContent()
        content.title = notification.title
        content.subtitle = notification.repoName
        content.body = notification.body
        content.threadIdentifier = notification.storePath
        if notification.playsSound {
            content.sound = .default
        }
        var userInfo: [AnyHashable: Any] = [UserInfoKey.repoPath: notification.repoPath]
        if let targetChangeId = notification.targetChangeId {
            userInfo[UserInfoKey.targetChangeId] = targetChangeId
        }
        content.userInfo = userInfo

        let request = UNNotificationRequest(identifier: notification.identifier, content: content, trigger: nil)
        await client.add(request)
        return true
    }

    @discardableResult
    func handleRemoteUpdates(_ updates: [String], repoPath: String, storePath: String, repoName: String) async -> Bool {
        var tracker = remoteUpdateTrackers[storePath, default: RemoteUpdateNotificationTracker()]
        let bookmarks = tracker.consume(updates: updates)
        remoteUpdateTrackers[storePath] = tracker
        guard let bookmarks else {
            if updates.isEmpty {
                clearDelivered(kind: .remoteUpdates, storePath: storePath)
            }
            return false
        }
        let notification = AppNotification(
            kind: .remoteUpdates,
            repoPath: repoPath,
            storePath: storePath,
            repoName: repoName,
            title: Localized.Repo.remoteUpdatesAvailable,
            body: Localized.Repo.changedOnRemote(bookmarks: bookmarks.joined(separator: ", "))
        )
        return await post(notification)
    }

    func resetRemoteUpdates(storePath: String) {
        remoteUpdateTrackers.removeValue(forKey: storePath)
        clearDelivered(kind: .remoteUpdates, storePath: storePath)
    }

    func clearDelivered(kind: AppNotificationKind, storePath: String) {
        client?.removeDeliveredNotifications(withIdentifiers: [AppNotification.identifier(kind: kind, storePath: storePath)])
    }

    func openSystemSettings() {
        NSWorkspace.shared.open(Self.systemSettingsURL)
    }

    func handleNotificationActivation(repoPath: String?, targetChangeId: String?) {
        guard let repoPath, !repoPath.isEmpty else {
            return
        }
        activateApp()
        onOpenRepo(repoPath, targetChangeId)
    }

    func presentationOptions(forRepoPath repoPath: String?, hasSound: Bool) -> UNNotificationPresentationOptions {
        if let repoPath, isRepoWindowActive(repoPath) {
            return []
        }
        return hasSound ? [.banner, .list, .sound] : [.banner, .list]
    }

    nonisolated func userNotificationCenter(
        _: UNUserNotificationCenter,
        willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        let repoPath = notification.request.content.userInfo[UserInfoKey.repoPath] as? String
        let hasSound = notification.request.content.sound != nil
        Task { @MainActor in
            completionHandler(presentationOptions(forRepoPath: repoPath, hasSound: hasSound))
        }
    }

    nonisolated func userNotificationCenter(
        _: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        let actionIdentifier = response.actionIdentifier
        let userInfo = response.notification.request.content.userInfo
        let repoPath = userInfo[UserInfoKey.repoPath] as? String
        let targetChangeId = userInfo[UserInfoKey.targetChangeId] as? String
        Task { @MainActor in
            if actionIdentifier == UNNotificationDefaultActionIdentifier {
                handleNotificationActivation(repoPath: repoPath, targetChangeId: targetChangeId)
            }
            completionHandler()
        }
    }
}
