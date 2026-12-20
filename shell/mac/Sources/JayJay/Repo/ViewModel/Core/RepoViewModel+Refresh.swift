import Foundation
import JayJayCore

struct RepoRefreshContent {
    let graph: GraphWithLayout
    let selectedChange: ChangeDetail?
    let workingCopyChangeId: String
    let workingCopyDescription: String
    let context: RepoRefreshContext?
}

enum BackgroundRefreshRequest {
    case checkOperation
    case reload
}

extension RepoViewModel {
    func handleOperationChange() {
        pendingBackgroundRefresh = pendingBackgroundRefresh ?? .checkOperation
        resumePendingBackgroundRefresh()
    }

    func handleWorkingCopyChange() {
        guard !isShuttingDown else { return }
        // Editing defers events even within the mutation echo window.
        if !isBackgroundRefreshSuspended,
           let last = lastInternalMutationAt, Date().timeIntervalSince(last) < 5
        {
            return
        }
        requestBackgroundReload()
    }

    /// Remote polls call this directly: each reports an operation once, so the echo window would drop it for good.
    func requestBackgroundReload() {
        guard !isShuttingDown else { return }
        pendingBackgroundRefresh = .reload
        resumePendingBackgroundRefresh()
    }

    func setBackgroundRefreshSuspended(_ suspended: Bool) {
        guard isBackgroundRefreshSuspended != suspended else { return }
        isBackgroundRefreshSuspended = suspended
        if !suspended, let summary = deferredRenameSummary {
            deferredRenameSummary = nil
            applyOrDeferRenameSummary(summary)
        }
        resumePendingBackgroundRefresh()
    }

    func fetchPrInfo(bookmarks: [String], keepingShown: Bool = false) {
        let bookmark = isShuttingDown ? nil : bookmarks.first
        if keepingShown, bookmark != nil {
            prFetchTask?.cancel()
        } else {
            clearPrInfo()
        }
        guard let bookmark else { return }
        prFetchTask = startRepoTask { [weak self, repo] in
            let info = repo.pullRequestInfo(bookmark: bookmark)
            guard !Task.isCancelled else { return }
            await self?.applyPrInfo(info)
        }
    }

    func clearPrInfo() {
        prFetchTask?.cancel()
        prFetchTask = nil
        prInfo = nil
    }

    @MainActor
    private func applyPrInfo(_ info: PrInfo?) {
        guard !isShuttingDown else { return }
        prInfo = info
    }

    func revealAncestors(of headChangeId: String, selecting revision: String) {
        reloadFilter(revsetFilterShowAncestors(state: revsetFilter, changeId: headChangeId), selecting: revision)
    }

    func applyFilter(_ newRevset: String, selecting revision: String) {
        let isEmpty = newRevset.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let filter = revsetFilterApply(state: revsetFilter, revset: isEmpty ? defaultRevsetPreset.revset : newRevset)
        let recent = recentRevsetsRemember(repositoryPath: primaryRoot, revset: filter.revset)
        reloadFilter(RevsetFilterState(revset: filter.revset, previous: filter.previous, recent: recent), selecting: revision)
    }

    func returnToPreviousRevset() {
        reloadFilter(revsetFilterBack(state: revsetFilter), selecting: "@")
    }

    func forgetRecentRevset(_ revset: String) {
        let recent = recentRevsetsForget(repositoryPath: primaryRoot, revset: revset)
        revsetFilter = RevsetFilterState(revset: revsetFilter.revset, previous: revsetFilter.previous, recent: recent)
    }

    private func reloadFilter(_ filter: RevsetFilterState, selecting revision: String) {
        revsetFilter = filter
        canLoadMore = Self.canLoadMore(revset: filter.revset, loadedCount: graphEntries.count)
        refresh(selecting: revision)
    }

    func visibleRevision(of rev: String) -> String? {
        guard let commitId = (try? repo.log(revset: rev))?.first?.commitId.id else { return nil }
        return changes.first { $0.commitId.id == commitId }?.selectionRevision
    }

    func revealParent(_ parentRevision: String, of revision: String) {
        if let parent = changes.first(where: { $0.matchesRevision(parentRevision) }) {
            revealInGraph(parent.selectionRevision)
        } else {
            revealAncestors(of: revision, selecting: parentRevision)
        }
    }

    func revealInGraph(_ revision: String) {
        dagRevealRequest = DAGRevealRequest(changeId: revision)
        select(changeId: revision)
    }

    func revealBookmark(_ target: BookmarkFilterTarget) {
        if let revision = visibleRevision(of: target.head) {
            revealInGraph(revision)
        } else {
            applyFilter(target.revset, selecting: target.head)
        }
    }

    func filterByBookmark(_ target: BookmarkFilterTarget) {
        applyFilter(target.revset)
    }

    func filterByWorkspace(name: String) {
        applyFilter(workspaceFilterRevset(name: name))
    }

    func revsetError(_ revset: String) -> String? {
        if repo.isRemote() || repo.isReadOnly() {
            return nil
        }
        do {
            try repo.checkRevset(revset: revset)
            return nil
        } catch {
            return error.friendlyDescription
        }
    }

    func refresh(
        selecting preferredRev: String? = nil,
        isAutoTriggered: Bool = false,
        snapshotWorkingCopy: Bool = true
    ) {
        sshState = repo.sshState()
        guard !isShuttingDown, sshConnected else { return }
        if isAutoTriggered, isRefreshingInFlight {
            pendingBackgroundRefresh = .reload
            return
        }
        refreshTask?.cancel()
        isRefreshingInFlight = true
        isRefreshingSilently = isAutoTriggered
        isLoading = graphEntries.isEmpty
        // A background refresh must not dismiss an error the user is still reading; manual refresh is an explicit retry.
        if !isAutoTriggered {
            error = nil
        }
        let currentSelection = selectedChangeId
        let requestedRevset = revset
        let snapshotWorkingCopy = snapshotWorkingCopy && !repo.isReadOnly()
        let shouldLoadBeforeSnapshot = graphEntries.isEmpty && snapshotWorkingCopy
        // A requested revision wins the first pass; later passes preserve subsequent user selections.
        let initialSelectionBaseline = preferredRev == nil ? selectedChangeIds : nil
        let repo = repo
        let load = { includeContext in
            try Self.loadRefreshContent(repo: repo, revset: requestedRevset, preferredRev: preferredRev ?? currentSelection, includeContext: includeContext)
        }
        refreshTask = startRepoTask { [weak self, repo] in
            var selectionBaseline = initialSelectionBaseline
            var isSnapshotting = false
            do {
                if shouldLoadBeforeSnapshot {
                    let content = try load(false)
                    guard !Task.isCancelled else { return }
                    selectionBaseline = await self?.applyRefreshContent(
                        content,
                        revset: requestedRevset,
                        isAutoTriggered: isAutoTriggered,
                        selectionBaseline: selectionBaseline
                    )
                }

                if snapshotWorkingCopy {
                    isSnapshotting = true
                    let isStale = try Self.snapshotIsStale(repo)
                    isSnapshotting = false
                    await self?.applyWorkingCopyStale(isStale)
                    guard !Task.isCancelled else { return }
                }

                let content = try load(true)
                guard !Task.isCancelled else { return }
                await self?.applyRefreshContent(
                    content,
                    revset: requestedRevset,
                    isAutoTriggered: isAutoTriggered,
                    selectionBaseline: selectionBaseline
                )
            } catch {
                guard !Task.isCancelled else { return }
                // A failed snapshot must still populate the context omitted from the first paint.
                let context = shouldLoadBeforeSnapshot ? try? RepoRefreshContext(repo: repo) : nil
                let statusBar: StatusBarSnapshot? = context == nil && repo.sshState() == .connected ? .load(from: repo) : nil
                await self?.applyRefreshFailure(error, presence: repo.workspacePresence(), context: context, statusBar: statusBar, showAsNotice: isAutoTriggered && isSnapshotting)
            }
        }
    }

    @MainActor
    @discardableResult
    func applyRefreshContent(
        _ content: RepoRefreshContent,
        revset: String,
        isAutoTriggered: Bool,
        selectionBaseline: [String]?
    ) -> [String]? {
        guard !Task.isCancelled, !isShuttingDown else { return selectionBaseline }
        let isRefreshComplete = content.context != nil
        if isAutoTriggered, isBackgroundRefreshSuspended {
            pendingBackgroundRefresh = .reload
            if isRefreshComplete {
                isRefreshingInFlight = false
            }
            return selectionBaseline
        }
        // A mutation picks its own selection, so only a background refresh keeps a compare or multi-selection.
        let keepsSelection = isAutoTriggered && compoundSelectionIsIntact(in: content.graph.entries.map(\.change))
        let selectsLoadedChange = !keepsSelection
            && (selectionBaseline == nil || selectionBaseline == selectedChangeIds)
        let shown = comparison == nil ? selectedChange?.info : nil
        apply(content, selectsLoadedChange: selectsLoadedChange)
        canLoadMore = Self.canLoadMore(
            revset: revset,
            loadedCount: content.graph.entries.count
        )
        let baseline = selectsLoadedChange ? selectedChangeIds : selectionBaseline
        guard isRefreshComplete else { return baseline }
        isRefreshingInFlight = false
        hasFinishedFirstLoad = true
        if !keepsSelection {
            refreshPrInfo(replacing: shown, isAutoTriggered: isAutoTriggered)
        }
        resumePendingBackgroundRefresh()
        return baseline
    }

    @MainActor
    private func refreshPrInfo(replacing shown: ChangeInfo?, isAutoTriggered: Bool) {
        let info = selectedChange?.info
        let bookmarks = info?.bookmarks ?? []
        guard let shown, shown.commitId.id == info?.commitId.id else {
            fetchPrInfo(bookmarks: bookmarks)
            return
        }
        if !isAutoTriggered || shown.bookmarks.first != bookmarks.first {
            fetchPrInfo(bookmarks: bookmarks, keepingShown: true)
        }
    }

    @MainActor
    private func applyWorkingCopyStale(_ isStale: Bool) {
        guard !isShuttingDown else { return }
        isWorkingCopyStale = isStale
        if !isStale {
            backgroundSnapshotError = nil
        }
    }

    @MainActor
    private func apply(_ content: RepoRefreshContent, selectsLoadedChange: Bool = true) {
        setGraph(content.graph.entries, graph: content.graph)
        if let context = content.context {
            apply(context)
        }
        if selectsLoadedChange {
            applySingleSelectedChange(content.selectedChange)
        }
        applyWorkingCopy(
            changeId: content.workingCopyChangeId,
            description: content.workingCopyDescription
        )
        isLoading = false
    }

    func loadMore() {
        guard !isShuttingDown, canLoadMore, let currentDepth = Self.defaultRevsetDepth(for: revset) else { return }

        let nextDepth = currentDepth + Self.defaultRevsetPageSize
        let nextRevset = Self.buildDefaultRevset(depth: nextDepth)
        let previousIds = Set(graphEntries.map(\.change.commitId.id))
        let preferredRev = selectedChangeId

        refreshTask?.cancel()
        isRefreshingInFlight = true
        error = nil

        refreshTask = startRepoTask { [weak self, repo] in
            do {
                let content = try Self.loadRefreshContent(
                    repo: repo,
                    revset: nextRevset,
                    preferredRev: preferredRev
                )
                guard !Task.isCancelled else { return }

                let didGrow = !Set(content.graph.entries.map(\.change.commitId.id)).isSubset(of: previousIds)
                let canLoadMore = didGrow && Self.canLoadMore(
                    revset: nextRevset,
                    loadedCount: content.graph.entries.count
                )

                guard !Task.isCancelled else { return }
                await self?.applyLoadMoreContent(
                    content,
                    canLoadMore: canLoadMore,
                    didGrow: didGrow,
                    revset: nextRevset
                )
            } catch {
                guard !Task.isCancelled else { return }
                let presence = repo.workspacePresence()
                await self?.applyRefreshFailure(error, presence: presence)
            }
        }
    }

    @MainActor
    private func applyLoadMoreContent(
        _ content: RepoRefreshContent,
        canLoadMore: Bool,
        didGrow: Bool,
        revset: String
    ) {
        guard !isShuttingDown else { return }
        apply(content)
        isRefreshingInFlight = false
        self.canLoadMore = canLoadMore
        if didGrow {
            revsetFilter = RevsetFilterState(revset: revset, previous: revsetFilter.previous, recent: revsetFilter.recent)
        }
        resumePendingBackgroundRefresh()
    }

    func resumePendingBackgroundRefresh(afterFailure: Bool = false) {
        if afterFailure, pendingBackgroundRefresh != nil {
            pendingBackgroundRefresh = .reload
        }
        guard !isShuttingDown, !isBackgroundRefreshSuspended, !isRefreshingInFlight,
              let pending = pendingBackgroundRefresh else { return }
        pendingBackgroundRefresh = nil
        // Compare only after a successful load; a failed load may have advanced the repo without updating the UI.
        if pending == .checkOperation, (try? repo.isAtOperationHead()) == true {
            return
        }
        refresh(isAutoTriggered: true)
    }

    private static func snapshotIsStale(_ repo: JayJayRepo) throws -> Bool {
        do {
            try repo.refreshWorkingCopy()
            return false
        } catch JayError.WorkingCopyStale {
            return true
        }
    }

    private static func loadRefreshContent(
        repo: JayJayRepo,
        revset: String,
        preferredRev: String?,
        includeContext: Bool = true
    ) throws -> RepoRefreshContent {
        let graph = try repo.logGraphWithLayout(revset: revset)
        let log = graph.entries.map(\.change)
        let selectedChange = try loadSelectedDetail(
            repo: repo,
            log: log,
            preferredRev: preferredRev
        )
        let workingCopy = log.first(where: { $0.isWorkingCopy })
        return try RepoRefreshContent(
            graph: graph,
            selectedChange: selectedChange,
            workingCopyChangeId: workingCopy?.changeId.id ?? "",
            workingCopyDescription: workingCopy?.description ?? "",
            context: includeContext ? RepoRefreshContext(repo: repo) : nil
        )
    }
}
