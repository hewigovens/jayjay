import Foundation

/// Tracks already-notified remote bookmarks so periodic checks only notify when new updates appear.
struct RemoteUpdateNotificationTracker {
    private var notifiedBookmarks: Set<String> = []

    /// Returns the sorted list of outdated bookmarks to notify about, or `nil` when nothing new appeared.
    mutating func consume(updates: [String]) -> [String]? {
        let current = Set(updates)
        if current.isEmpty {
            notifiedBookmarks.removeAll()
            return nil
        }
        let hasNewUpdates = !current.isSubset(of: notifiedBookmarks)
        notifiedBookmarks = current
        return hasNewUpdates ? updates : nil
    }

    mutating func reset() {
        notifiedBookmarks.removeAll()
    }
}
