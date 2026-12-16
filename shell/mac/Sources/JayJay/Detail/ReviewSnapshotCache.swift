import JayJayCore

/// Loading a file changes the available evidence. Only a changed rollup should invalidate the detail pane.
final class ReviewSnapshotCache {
    private var snapshots: [ReviewSnapshotKey: ReviewFileSnapshot] = [:]
    private var resolved: Set<ReviewSnapshotKey> = []

    subscript(key: ReviewSnapshotKey) -> ReviewFileSnapshot? {
        snapshots[key]
    }

    func isResolved(_ key: ReviewSnapshotKey) -> Bool {
        resolved.contains(key)
    }

    @discardableResult
    func record(_ snapshot: ReviewFileSnapshot?, for key: ReviewSnapshotKey) -> Bool {
        let value = snapshot?.fingerprints.isEmpty == false ? snapshot : nil
        resolved.insert(key)
        guard snapshots[key] != value else { return false }
        snapshots[key] = value
        return true
    }

    func retain(_ keys: Set<ReviewSnapshotKey>) {
        snapshots = snapshots.filter { keys.contains($0.key) }
        resolved.formIntersection(keys)
    }
}

/// Cache key for a loaded snapshot. Path alone would let a refreshed file reuse the snapshot of its previous contents.
struct ReviewSnapshotKey: Hashable {
    let path: String
    let identity: String
}

extension DiffHunk {
    var reviewSnapshotKey: ReviewSnapshotKey {
        ReviewSnapshotKey(path: path, identity: reviewIdentity)
    }

    var isReviewable: Bool {
        !isSubmodulePlaceholder && !reviewIdentity.isEmpty
    }
}
