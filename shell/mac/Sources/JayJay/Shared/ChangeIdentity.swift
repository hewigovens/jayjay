import JayJayCore

extension ChangeInfo {
    var isRoot: Bool { parents.isEmpty && !commitId.id.isEmpty && commitId.id.allSatisfy { $0 == "0" } }

    var selectionRevision: String {
        isDivergent || isHidden ? commitId.id : changeId.id
    }

    /// Mirrors `ChangeInfo::accepts_review_marks` in jayjay-primitives.
    var acceptsReviewMarks: Bool {
        !isImmutable && (isWorkingCopy || !isDivergent)
    }

    /// Mirrors `ChangeInfo::matches_revision` in jayjay-primitives.
    func matchesRevision(_ rev: String) -> Bool {
        commitId.id == rev || (!isHidden && changeId.id == rev)
    }
}
