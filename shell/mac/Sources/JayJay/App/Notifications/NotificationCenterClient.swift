import Foundation
import UserNotifications

enum NotificationAuthorizationStatus: Equatable, Sendable {
    case notDetermined
    case denied
    case authorized
}

protocol NotificationCenterClient: AnyObject {
    func setDelegate(_ delegate: (any UNUserNotificationCenterDelegate)?)
    func authorizationStatus() async -> NotificationAuthorizationStatus
    func requestAuthorization(options: UNAuthorizationOptions) async -> Bool
    func add(_ request: UNNotificationRequest) async
    func removeDeliveredNotifications(withIdentifiers identifiers: [String])
}

final class SystemNotificationCenterClient: NotificationCenterClient {
    /// `UNUserNotificationCenter.current()` traps outside a `.app` bundle, and tests must not trigger system prompts.
    static var isAvailableInCurrentProcess: Bool {
        let env = ProcessInfo.processInfo.environment
        return Bundle.main.bundleURL.pathExtension == "app"
            && Bundle.main.bundleIdentifier != nil
            && env["XCTestConfigurationFilePath"] == nil
            && env["JAYJAY_DISABLE_NOTIFICATIONS"] == nil
    }

    private let center: UNUserNotificationCenter

    init(center: UNUserNotificationCenter = .current()) {
        self.center = center
    }

    func setDelegate(_ delegate: (any UNUserNotificationCenterDelegate)?) {
        center.delegate = delegate
    }

    func authorizationStatus() async -> NotificationAuthorizationStatus {
        let settings = await center.notificationSettings()
        switch settings.authorizationStatus {
            case .authorized, .provisional, .ephemeral:
                return .authorized
            case .denied:
                return .denied
            case .notDetermined:
                return .notDetermined
            @unknown default:
                return .notDetermined
        }
    }

    func requestAuthorization(options: UNAuthorizationOptions) async -> Bool {
        (try? await center.requestAuthorization(options: options)) ?? false
    }

    func add(_ request: UNNotificationRequest) async {
        try? await center.add(request)
    }

    func removeDeliveredNotifications(withIdentifiers identifiers: [String]) {
        center.removeDeliveredNotifications(withIdentifiers: identifiers)
    }
}
