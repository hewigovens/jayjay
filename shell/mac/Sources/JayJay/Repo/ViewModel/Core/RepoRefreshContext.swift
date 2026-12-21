import JayJayCore

struct RepoRefreshContext {
    let bookmarks: [BookmarkInfo]
    let tags: [TagInfo]
    let revsetVocabulary: RevsetVocabulary
    let workspaces: [WorkspaceInfo]?
    let trunkName: String
    let prHostName: String?
    let hasWebRemote: Bool
    let avatarRemote: String?
    let uploadTitle: String?
    let gerritUpdateTitle: String?
    let fixUnavailableReason: String?
    let bisectState: BisectState?
    let lastFetchedAt: Int64?
    let remoteUpdates: [String]
    let statusBar: StatusBarSnapshot

    init(repo: JayJayRepo) throws {
        let context = try repo.repositoryContext()
        bisectState = context.bisectState
        bookmarks = context.bookmarks
        tags = context.tags
        revsetVocabulary = context.vocabulary
        workspaces = context.workspaces
        trunkName = context.trunkName
        prHostName = context.prHostName
        avatarRemote = context.githubRemote
        hasWebRemote = context.hasWebRemote
        uploadTitle = context.uploadTitle
        gerritUpdateTitle = context.gerritUpdateTitle
        fixUnavailableReason = context.fixUnavailableReason
        lastFetchedAt = lastFetchTime(repositoryPath: repo.primaryRoot())
        remoteUpdates = context.remoteUpdates
        statusBar = StatusBarSnapshot(
            workingCopyStats: context.workingCopyStats,
            currentOperationDescription: context.operation,
            undoState: context.undo,
            operations: context.operations
        )
    }
}

@MainActor
extension RepoViewModel {
    func apply(_ context: RepoRefreshContext) {
        bisect.state = context.bisectState
        bookmarks = context.bookmarks
        tags = context.tags
        revsetVocabulary = context.revsetVocabulary
        if let workspaces = context.workspaces {
            self.workspaces = workspaces
        }
        trunkName = context.trunkName
        prHostName = context.prHostName
        avatarRemote = context.avatarRemote
        hasWebRemote = context.hasWebRemote
        uploadTitle = context.uploadTitle
        gerritUpdateTitle = context.gerritUpdateTitle
        fixUnavailableReason = context.fixUnavailableReason
        lastFetchedAt = context.lastFetchedAt
        remoteUpdates = context.remoteUpdates
        apply(context.statusBar)
    }
}
