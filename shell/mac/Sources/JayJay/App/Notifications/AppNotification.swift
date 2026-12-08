import Foundation

enum AppNotificationKind: String, Sendable {
    case remoteUpdates = "remote-updates"
}

struct AppNotification: Equatable, Sendable {
    let kind: AppNotificationKind
    let repoPath: String
    /// Shared store path so sibling workspaces of one repository coalesce into a single notification thread.
    let storePath: String
    let repoName: String
    let title: String
    let body: String
    var targetChangeId: String?
    var playsSound = false

    static func identifier(kind: AppNotificationKind, storePath: String) -> String {
        "\(kind.rawValue):\(storePath)"
    }

    var identifier: String {
        Self.identifier(kind: kind, storePath: storePath)
    }
}
