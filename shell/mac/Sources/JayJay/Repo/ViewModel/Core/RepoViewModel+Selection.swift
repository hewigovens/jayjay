import AppKit
import Foundation
import JayJayCore

extension RepoViewModel {
    /// A held arrow key repeats faster than a detail can load; coalescing loads the change the key settles on.
    static var keyRepeatWindow: Duration {
        .seconds(NSEvent.keyRepeatInterval * 1.5)
    }

    func select(changeId: String?, coalescing: Bool) {
        let wasComparing = comparison != nil
        comparisonRequestId &+= 1
        comparison = nil
        let requestedRev = normalizedSelectionRevision(for: changeId)
        selectedChangeId = requestedRev
        selectedChangeIds = requestedRev.map { [$0] } ?? []
        selectedChangeAnchorId = requestedRev
        if let current = evolog, requestedRev != current.rev {
            evolog = requestedRev.map { EvologState(rev: $0) }
        }
        selectionLoadTask?.cancel()
        guard let requestedRev else {
            selectedChange = nil
            return
        }
        if wasComparing {
            selectedChange = nil
        }
        let now = ContinuousClock.now
        let repeating = coalescing && (lastKeyboardSelection.map { now - $0 < Self.keyRepeatWindow } ?? false)
        lastKeyboardSelection = coalescing ? now : nil
        guard repeating else {
            loadSelectedChange(requestedRev)
            return
        }
        selectionLoadTask = Task { [weak self] in
            try? await Task.sleep(for: Self.keyRepeatWindow)
            guard !Task.isCancelled, let self, selectedChangeId == requestedRev else { return }
            loadSelectedChange(requestedRev)
        }
    }

    private func loadSelectedChange(_ requestedRev: String) {
        if let evolog, evolog.rev == requestedRev, evolog.entries == nil {
            loadEvolog(rev: requestedRev)
        }
        selectionLoadTask = runRepoTask {
            try Self.loadSummaryWithConflicts(
                repo: $0,
                rev: requestedRev
            )
        } onSuccess: { viewModel, detail in
            guard viewModel.selectedChangeId == requestedRev else { return }
            viewModel.applySingleSelectedChange(detail)
            viewModel.fetchPrInfo(bookmarks: detail.info.bookmarks)
        } onFailure: { viewModel, error in
            guard viewModel.selectedChangeId == requestedRev else { return }
            viewModel.selectedChange = nil
            viewModel.present(error: error)
        }
    }

    func applySingleSelectedChange(_ detail: ChangeDetail?) {
        comparisonRequestId &+= 1
        comparison = nil
        selectedChange = detail
        let revision = detail?.info.selectionRevision
        if let detail, let revision, let current = evolog {
            if revision != selectedChangeId {
                evolog = EvologState(rev: revision)
                loadEvolog(rev: revision)
            } else if let latest = current.entries?.first, latest.commitId.id != detail.info.commitId.id {
                loadEvolog(rev: revision)
            }
        }
        selectedChangeId = revision
        selectedChangeIds = selectedChangeId.map { [$0] } ?? []
        selectedChangeAnchorId = selectedChangeId
        if deferredRenameSummary?.info.commitId.id != detail?.info.commitId.id {
            deferredRenameSummary = nil
        }
        if let detail, detail.renamesPending {
            loadPendingRenames(for: detail)
        }
    }

    /// A change large enough to defer rename detection shows its files first; this replaces them once the renames are paired.
    private func loadPendingRenames(for detail: ChangeDetail) {
        let commitId = detail.info.commitId.id
        guard pendingRenamesCommitId != commitId else { return }
        pendingRenamesCommitId = commitId
        let rev = detail.info.selectionRevision
        let finish = { (viewModel: RepoViewModel) in
            if viewModel.pendingRenamesCommitId == commitId {
                viewModel.pendingRenamesCommitId = nil
            }
        }
        runRepoTask {
            try Self.loadSummaryWithConflicts(repo: $0, rev: rev, deferringRenames: false)
        } onSuccess: { viewModel, full in
            finish(viewModel)
            viewModel.applyOrDeferRenameSummary(full)
        } onFailure: { viewModel, _ in
            finish(viewModel)
        }
    }

    func applyOrDeferRenameSummary(_ summary: ChangeDetail) {
        guard comparison == nil, let shown = selectedChange, shown.renamesPending,
              shown.info.commitId.id == summary.info.commitId.id,
              selectedChangeId == shown.info.selectionRevision
        else { return }
        if isBackgroundRefreshSuspended {
            deferredRenameSummary = summary
        } else {
            selectedChange = summary
        }
    }

    /// Call before `changes` is replaced: a revset that is not a change in the graph (bookmark, fork point) can move unseen, so it never counts as intact.
    func compoundSelectionIsIntact(in refreshed: [ChangeInfo]) -> Bool {
        guard comparison != nil || selectedChangeIds.count > 1 else { return false }
        let isIntact = { (revision: String) in
            guard let was = self.changes.first(where: { $0.matchesRevision(revision) }) else { return false }
            return refreshed.contains { $0.commitId.id == was.commitId.id && $0.matchesRevision(revision) }
        }
        guard selectedChangeIds.allSatisfy(isIntact) else { return false }
        guard let comparison, comparison.display?.isCombinedSelection != true else { return true }
        // A listed parent is a commit id, which cannot move unseen the way a revset can.
        let isListedParent = { (revision: String) in refreshed.contains { $0.parents.contains(revision) } }
        return [comparison.fromRevision, comparison.toId].allSatisfy { isIntact($0) || isListedParent($0) }
    }

    func compareWith(from: String, to: String) {
        compareWith(
            from: from,
            to: to,
            display: JayJayCore.compareDisplay(fromRev: from, toRev: to, changes: changes),
            selectedChangeIds: []
        )
    }

    var showsSingleChange: Bool {
        selectedChangeId != nil && comparison == nil && selectedChangeIds.count <= 1
    }

    /// False while the pane still shows the previous change.
    var showsLoadedSingleChange: Bool {
        showsSingleChange && selectedChange?.info.selectionRevision == selectedChangeId
    }

    private var currentSelection: OrderedSelection {
        let activeRevisions = selectedChangeIds.isEmpty
            ? selectedChangeId.map { [$0] } ?? []
            : selectedChangeIds
        let primaryRevision = selectedChangeId.flatMap { activeRevisions.contains($0) ? $0 : nil }
        return orderedSelection(
            selected: activeRevisions,
            primary: primaryRevision ?? activeRevisions.first,
            anchor: selectedChangeAnchorId
        )
    }

    func updateSelection(changeId: String, click: SelectionClick) {
        let orderedRevisions = changes.map(\.selectionRevision)
        let selection = applySelectionClick(
            selection: currentSelection,
            click: click,
            id: normalizedSelectionRevision(for: changeId) ?? changeId,
            order: orderedRevisions
        )
        let selected = Set(selection.selected)
        let selectedChanges = changes.filter { selected.contains($0.selectionRevision) }
        switch selectedChanges.count {
            case 0:
                select(changeId: nil)
            case 1:
                select(changeId: selectedChanges[0].selectionRevision)
            default:
                if hasCombinedDiff(commitIds: selectedChanges.map(\.commitId.id)) {
                    guard let combined = combinedCompareState(changes: selectedChanges) else { return }
                    compareWith(
                        from: combined.fromRev,
                        to: combined.toRev,
                        display: combined.display,
                        selectedChangeIds: selectedChanges.map(\.selectionRevision),
                        primarySelectionId: selection.primary,
                        selectionAnchorId: selection.anchor
                    )
                } else if selectedChanges.count == 2 || !selectionIsContiguous(selection: selection, order: orderedRevisions) {
                    guard let newest = selectedChanges.first,
                          let oldest = selectedChanges.last
                    else { return }
                    compareWith(
                        from: oldest.commitId.id,
                        to: newest.commitId.id,
                        display: JayJayCore.compareDisplay(
                            fromRev: oldest.commitId.id,
                            toRev: newest.commitId.id,
                            changes: selectedChanges
                        ),
                        selectedChangeIds: selectedChanges.map(\.selectionRevision),
                        primarySelectionId: selection.primary,
                        selectionAnchorId: selection.anchor
                    )
                } else {
                    showSelectionWithoutDiff(
                        selectedChanges.map(\.selectionRevision),
                        primaryID: selection.primary,
                        anchorID: selection.anchor
                    )
                }
        }
    }

    private func showSelectionWithoutDiff(_ selectedIds: [String], primaryID: String?, anchorID: String?) {
        clearSingleChangePresentation()
        comparisonRequestId &+= 1
        selectionLoadTask?.cancel()
        comparison = nil
        selectedChange = nil
        selectedChangeId = primaryID ?? selectedIds.first
        selectedChangeIds = selectedIds
        selectedChangeAnchorId = anchorID
    }

    func diffBookmark(_ request: BookmarkDiffRequest) {
        let compare = bookmarkDiffCompareState(request: request)
        compareWith(
            from: compare.fromRev,
            to: compare.toRev,
            display: compare.display,
            selectedChangeIds: []
        )
    }

    private func compareWith(
        from: String,
        to: String,
        display: CompareDisplay?,
        selectedChangeIds: [String],
        primarySelectionId: String? = nil,
        selectionAnchorId: String? = nil
    ) {
        clearSingleChangePresentation()
        let fallbackSelectionId = primarySelectionId ?? selectedChangeIds.first ?? selectedChangeId
        comparisonRequestId &+= 1
        let requestId = comparisonRequestId
        selectionLoadTask?.cancel()
        comparison = Comparison(fromId: from, toId: to, display: display)
        self.selectedChangeIds = selectedChangeIds
        selectedChangeId = primarySelectionId ?? to
        selectedChangeAnchorId = selectionAnchorId
        runRepoTask {
            let detail = try $0.interdiffSummary(fromRev: from, toRev: to)
            // Resolve mutable change IDs so both sides of the cache key are content-addressed and cannot serve a stale interdiff after an amend.
            let fromCommitId = (try? $0.log(revset: from))?.first?.commitId.id
            return (detail, fromCommitId)
        } onSuccess: { viewModel, result in
            guard viewModel.comparisonRequestId == requestId else { return }
            let (detail, fromCommitId) = result
            viewModel.selectedChange = detail
            if viewModel.selectedChangeIds.isEmpty {
                viewModel.selectedChangeId = detail.info.selectionRevision
            }
            if let fromCommitId, !fromCommitId.isEmpty {
                viewModel.comparison?.fromId = fromCommitId
            }
        } onFailure: { viewModel, error in
            guard viewModel.comparisonRequestId == requestId else { return }
            viewModel.select(changeId: fallbackSelectionId)
            viewModel.present(error: error)
        }
    }

    private func clearSingleChangePresentation() {
        dismissEvolog()
        clearPrInfo()
    }

    var canReverseCompare: Bool {
        guard let comparison else { return false }
        guard selectedChangeIds.count > 1 else { return true }
        let selectedIds = Set(selectedChangeIds)
        let selectedChanges = changes.filter { selectedIds.contains($0.selectionRevision) }
        return selectedChanges.contains { $0.matchesRevision(comparison.fromId) }
            && selectedChanges.contains { $0.matchesRevision(comparison.toId) }
    }

    func reverseCompare() {
        guard canReverseCompare, let comparison else { return }
        compareWith(
            from: comparison.toId,
            to: comparison.fromId,
            display: comparison.display.map { reversedCompareDisplay(display: $0) },
            selectedChangeIds: selectedChangeIds,
            primarySelectionId: selectedChangeIds.count > 1 ? selectedChangeId : nil,
            selectionAnchorId: selectedChangeIds.count > 1 ? selectedChangeAnchorId : nil
        )
    }

    func clearCompare() {
        select(changeId: selectedChangeId)
    }

    /// Load summary and add working-copy-only shell projections.
    static func loadSummaryWithConflicts(
        repo: JayJayRepo,
        rev: String,
        deferringRenames: Bool = true
    ) throws -> ChangeDetail {
        var detail = try deferringRenames ? repo.showSummaryDeferringRenames(rev: rev) : repo.showSummary(rev: rev)
        var hunks = detail.diff
        if detail.info.isWorkingCopy {
            let trackedGitLfsPaths = Set((try? repo.gitLfsPaths(paths: hunks.map(\.path))) ?? [])
            if !trackedGitLfsPaths.isEmpty {
                hunks = hunks.map { hunk in
                    guard trackedGitLfsPaths.contains(hunk.path) else { return hunk }
                    return DiffHunk(
                        path: hunk.path,
                        oldPath: hunk.oldPath,
                        oldContent: "<git lfs tracked file>",
                        newContent: "<git lfs tracked file>",
                        oldPreview: nil,
                        newPreview: nil,
                        hunkType: hunk.hunkType,
                        supportsConflictEditor: hunk.supportsConflictEditor,
                        reviewIdentity: hunk.reviewIdentity,
                        projection: hunk.projection,
                        matchesSource: hunk.matchesSource
                    )
                }
            }
        }

        detail = ChangeDetail(info: detail.info, diff: hunks, renamesPending: detail.renamesPending)
        return detail
    }

    static func loadSelectedDetail(
        repo: JayJayRepo,
        log: [ChangeInfo],
        preferredRev: String?
    ) throws -> ChangeDetail? {
        var candidates = [String]()
        if let preferredRev, !preferredRev.isEmpty {
            let normalized = log.first(where: { $0.matchesRevision(preferredRev) })?.selectionRevision ?? preferredRev
            candidates.append(normalized)
        }
        if let firstRev = log.first?.selectionRevision, !candidates.contains(firstRev) {
            candidates.append(firstRev)
        }

        for candidate in candidates {
            guard let detail = try? loadSummaryWithConflicts(
                repo: repo,
                rev: candidate
            ) else { continue }
            if log.contains(where: { $0.commitId == detail.info.commitId }) {
                return detail
            }
        }

        return nil
    }

    private func normalizedSelectionRevision(for rev: String?) -> String? {
        guard let rev else { return nil }
        return changes.first(where: { $0.matchesRevision(rev) })?.selectionRevision ?? rev
    }
}
