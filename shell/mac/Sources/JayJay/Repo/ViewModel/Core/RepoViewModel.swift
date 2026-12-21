import Foundation
import JayJayCore

@Observable
final class RepoViewModel: ChangeActions, DAGActions, BookmarkActions, TagActions, RevsetActions {
    static let defaultRevsetPageSize = 20

    var sshState = ConnectionState.connected
    var isReconnectingSSH = false
    var sshConnectionError: String?

    let repoPath: String
    var repositoryAlias: String?
    /// Secondary workspaces are named after their checkout; the title shows the primary repo instead.
    var repositoryName: String { repositoryAlias ?? primaryRoot.repositoryLocationURL.repositoryDisplayName }
    var currentWorkspaceName: String? {
        workspaces.count > 1 ? workspaces.first(where: \.isCurrent)?.name : nil
    }

    var workspaceName: String {
        workspaces.first(where: \.isCurrent)?.name ?? repo.workspaceName()
    }

    var windowTitle: String {
        guard let repositoryAlias else { return repoPath.repositoryLocationURL.repositoryDisplayName }
        if let currentWorkspaceName {
            return "\(repositoryAlias) / \(currentWorkspaceName)"
        }
        return repositoryAlias
    }
    let primaryRoot: String
    private(set) var graphEntries: [GraphEntry] = []
    private(set) var dagLayout = DAGLayout(entries: [])
    /// Views key derived work on this so the entries are compared once per refresh, not per body pass.
    private(set) var graphGeneration: UInt64 = 0
    @ObservationIgnored private(set) var selectionGraph: DagSelectionGraph?
    @ObservationIgnored private var capabilitiesKey: (UInt64, [String])?
    @ObservationIgnored private var cachedCapabilities = DAGSelectionCapabilities.empty
    private(set) var changes: [ChangeInfo] = []
    private(set) var changeCounts = GraphCounts(divergent: 0, conflicted: 0)

    /// Pass `graph: nil` only where the entries were patched locally and no core call laid them out.
    func setGraph(_ entries: [GraphEntry], graph: GraphWithLayout? = nil) {
        let changed = entries != graphEntries
        graphEntries = entries
        changes = entries.map(\.change)
        changeCounts = graph?.counts ?? graphCounts(entries: entries)
        dagLayout = graph.map { DAGLayout(data: $0.layout) } ?? DAGLayout(entries: entries)
        selectionGraph = graph?.selection ?? DagSelectionGraph(entries: entries)
        if changed {
            graphGeneration &+= 1
        }
    }

    func hasCombinedDiff(commitIds: [String]) -> Bool {
        selectionGraph?.selectionState(selectedCommitIds: commitIds).canDiff ?? false
    }

    var selectionCapabilities: DAGSelectionCapabilities {
        let selectedRevisions = selectedChangeIds.isEmpty
            ? [selectedChangeId].compactMap { $0 } : selectedChangeIds
        let key = (graphGeneration, selectedRevisions)
        if let capabilitiesKey, capabilitiesKey == key {
            return cachedCapabilities
        }
        guard let selectionGraph else { return .empty }
        let selected = Set(selectedRevisions)
        let commitIds = changes.filter { selected.contains($0.selectionRevision) }.map(\.commitId.id)
        cachedCapabilities = DAGSelectionCapabilities(
            graph: selectionGraph,
            entries: graphEntries,
            selectedCommitIds: commitIds
        )
        capabilitiesKey = key
        return cachedCapabilities
    }

    func change(for rev: String) -> ChangeInfo? {
        changes.first(where: { $0.matchesRevision(rev) })
    }

    var selectedChange: ChangeDetail?
    var selectedChangeId: String?
    var selectedChangeIds: [String] = []
    @ObservationIgnored var selectedChangeAnchorId: String?
    @ObservationIgnored var selectionLoadTask: Task<Void, Never>?
    @ObservationIgnored var pendingRenamesCommitId: String?
    @ObservationIgnored var deferredRenameSummary: ChangeDetail?
    @ObservationIgnored var lastKeyboardSelection: ContinuousClock.Instant?
    @ObservationIgnored var comparisonRequestId: UInt64 = 0
    var comparison: Comparison?
    var bookmarks: [BookmarkInfo] = []
    var tags: [TagInfo] = []
    /// Refs, tags and aliases the revset bar completes from; loaded with the graph, not on each keystroke.
    var revsetVocabulary = RevsetVocabulary(aliases: [], bookmarks: [], tags: [], workspaces: [])
    var workspacesByName: [String: WorkspaceInfo] {
        Dictionary(uniqueKeysWithValues: workspaces.map { ($0.name, $0) })
    }

    var conflictedBookmarkNames: Set<String> {
        Set(bookmarks.filter(\.isConflicted).map(\.name))
    }

    var remoteTagNames: Set<String> {
        Set(tags.filter { !$0.trackedRemotes.isEmpty }.map(\.name))
    }

    var workingCopyDescription: String = ""
    /// Change ID the commit-box draft belongs to; when @ moves to a described change, the draft is reseeded from that description.
    var workingCopyChangeId: String = ""
    var workingCopyStats: DiffStats?
    var currentOperationDescription: String = ""
    var undoState: UndoState?
    /// Mutations started and not yet finished; undo and redo wait for them so they never step past an action still landing.
    var pendingMutations = 0
    var commitSummaryDraft: String = ""
    var commitDescriptionDraft: String = ""
    var isCommitting = false
    /// `nil` until the first refresh.
    var recentOperations: RecentOperations?
    var pendingConflictEditor: (commitId: String, path: String)?
    var fileRevealRequest: FileRevealRequest?
    @ObservationIgnored var fileRevealCompletion: CheckedContinuation<Bool, Never>?
    var error: String?
    var workspaceVanished = false
    var backgroundSnapshotError: String?
    var isWorkingCopyStale = false
    var info: String?
    var actionNotice: RepoActionNotice?
    /// An operation the user asked to undo after the repo moved past it; the window shows it in the Operation Log instead.
    var operationLogRequest: String?
    var undoUnavailableReason: String?
    /// A tracked bookmark just moved by drag, awaiting an optional one-click push.
    var pendingPushBookmark: String?
    var workspaces: [WorkspaceInfo] = []
    var isLoading = false
    var canLoadMore = true
    let reviewStore = ReviewStore()
    let diffStore = DiffStore()

    var revsetFilter = RevsetFilterState(revset: defaultRevset(), previous: nil, recent: [])
    var dagRevealRequest: DAGRevealRequest?

    var revset: String {
        revsetFilter.revset
    }

    let repo: JayJayRepo
    let defaultRevsetPreset: RevsetPreset

    /// Huge checkouts (e.g. chromium) skip the working-copy snapshot on open; small repos refresh eagerly.
    let workingCopyIsLarge: Bool

    var aiProvider: String = ""
    var successActionSignal = 0
    private var fsWatcher: RepoFSWatcher?
    var refreshTask: Task<Void, Never>?
    /// A superseded refresh stays registered: cancellation cannot interrupt synchronous FFI.
    var repoTasks: [UUID: Task<Void, Never>] = [:]
    var isShuttingDown = false
    /// The workspace this model's window is switching to; the model is kept only so a failed switch can fall back to it.
    @ObservationIgnored var switchTarget: String?
    /// Stamp set by `perform()` so handleWorkingCopyChange can suppress its own FS echo.
    var lastInternalMutationAt: Date?
    /// FS-triggered refreshes wait while a sheet or editor owns transient user input.
    var isBackgroundRefreshSuspended = false
    var pendingBackgroundRefresh: BackgroundRefreshRequest?
    /// True while a refresh task is running — gates FS-triggered re-entry.
    var isRefreshingInFlight: Bool = false {
        didSet {
            if !isRefreshingInFlight {
                isRefreshingSilently = false
            }
        }
    }

    /// A background refresh leaves the toolbar spinner still.
    var isRefreshingSilently = false
    /// Refresh context such as bookmarks lands after the first graph paint.
    var hasFinishedFirstLoad = false
    var isPullingInFlight = false
    var isPushingInFlight = false
    var pullSync: JayJaySyncToken?
    var pushSync: JayJaySyncToken?
    /// Unix milliseconds.
    var lastFetchedAt: Int64?
    var remoteUpdates: [String] = []
    @ObservationIgnored var remoteCheckSync: JayJaySyncToken?
    var isAddingWorkspace = false
    var isResolvingPullRequest = false
    var isImportingPullRequest = false
    var pullRequestImportSync: JayJaySyncToken?
    var bisect = BisectModel()
    var prInfo: PrInfo?
    var prFetchTask: Task<Void, Never>?
    var trunkName = "trunk"
    var prHostName: String?
    var avatarRemote: String?
    var hasWebRemote = false
    var uploadTitle: String?
    var gerritUpdateTitle: String?
    var fixUnavailableReason: String?
    var evolog: EvologState?
    var evologTask: Task<Void, Never>?
    var isRestoringEvologVersion = false

    convenience init(path: String) throws {
        let repo = try JayJayRepo.open(path: path)
        self.init(
            path: path,
            repo: repo,
            primaryRoot: repo.primaryRoot(),
            repositoryAlias: try repo.repositoryAlias(),
            workingCopyIsLarge: repo.workingCopyIsLarge(),
            defaultRevsetPreset: repo.defaultRevsetPreset()
        )
    }

    /// Designated init taking values `openRepo()` precomputes off the main thread (blocking FFI)
    /// so window open never stalls. `prHostName` stays nil here; the first refresh populates it.
    init(
        path: String,
        repo: JayJayRepo,
        primaryRoot: String,
        repositoryAlias: String?,
        workingCopyIsLarge: Bool,
        defaultRevsetPreset: RevsetPreset
    ) {
        repoPath = path
        self.repositoryAlias = repositoryAlias
        self.primaryRoot = primaryRoot
        self.repo = repo
        sshState = repo.sshState()
        self.defaultRevsetPreset = defaultRevsetPreset
        self.workingCopyIsLarge = workingCopyIsLarge
        if !repo.isReadOnly() {
            fsWatcher = RepoFSWatcher(
                repoPath: path,
                primaryRoot: primaryRoot,
                onChange: { [weak self] in self?.handleOperationChange() },
                onWorkingCopyChange: { [weak self] in self?.handleWorkingCopyChange() },
                isRelevantWorkingCopyChange: { [repo] paths in
                    (try? repo.hasUnignoredWorkingCopyPaths(paths: paths)) ?? true
                }
            )
        }
        revsetFilter = RevsetFilterState(revset: defaultRevsetPreset.revset, previous: nil, recent: recentRevsets(repositoryPath: primaryRoot))
    }

    @MainActor
    func beginShutdown() {
        guard !isShuttingDown else { return }
        isShuttingDown = true
        repoTasks.values.forEach { $0.cancel() }
        remoteCheckSync?.cancel()
        refreshTask = nil
        prFetchTask = nil
    }

    @MainActor
    func windowWillClose() {
        stopBisectForShutdown()
        beginShutdown()
    }

    @MainActor
    func prepareForTermination() {
        stopBisectForShutdown()
        beginShutdown()
        repo.cancelRunningJjProcesses()
    }

    func stopBisectForShutdown() {
        if let sync = bisect.beginStop() {
            sync.cancel()
        }
        try? repo.shutdownBisect()
        bisect.state = nil
        bisect.finishActivity()
    }

    @MainActor
    func prepareForRemoval() async {
        beginShutdown()
        while let task = repoTasks.values.first {
            await task.value
        }
    }

    @MainActor
    func resumeAfterFailedRemoval() {
        guard isShuttingDown else { return }
        isShuttingDown = false
        refresh()
    }

    static func buildDefaultRevset(depth: Int) -> String {
        defaultRevsetWithDepth(depth: UInt32(depth))
    }

    static func defaultRevsetDepth(for revset: String) -> Int? {
        JayJayCore.defaultRevsetDepth(revset: revset).map(Int.init)
    }

    static func canLoadMore(revset: String, loadedCount: Int) -> Bool {
        guard let depth = defaultRevsetDepth(for: revset) else { return false }
        return loadedCount >= depth
    }
}
