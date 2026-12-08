import AppKit
import Foundation
import JayJayCore

extension RepoViewModel {
    /// Core throttles `checkRemoteUpdates` to 10 minutes; wait slightly past that so each background wake runs.
    static let remoteUpdateCheckInterval: Duration = .seconds(10 * 60 + 2)

    func gitFetch() {
        if repo.isReadOnly() {
            refresh(snapshotWorkingCopy: false)
            return
        }
        let root = primaryRoot
        performPull { repo, sync in
            let result = try repo.gitFetch(sync: sync)
            recordFetchTime(repositoryPath: root)
            return result
        }
    }

    /// Core throttles the check, so every window activation may call this.
    func checkRemoteUpdates() {
        guard remoteCheckSync == nil, !isPullingInFlight, !isShuttingDown, sshConnected else { return }
        let sync = repo.syncToken()
        remoteCheckSync = sync
        runRepoTask { repo in
            try repo.checkRemoteUpdates(sync: sync)
        } onSuccess: { viewModel, updates in
            viewModel.remoteCheckSync = nil
            viewModel.remoteUpdates = updates
        } onFailure: { viewModel, _ in
            viewModel.remoteCheckSync = nil
        }
    }

    func gitPullBookmark(name: String) {
        performPull { repo, sync in
            try repo.gitPullBookmark(bookmark: name, sync: sync)
        }
    }

    func gitPush(bookmark: String = "") {
        _ = gitPushIfIdle(bookmark: bookmark)
    }

    @discardableResult
    func gitPushIfIdle(bookmark: String) -> Bool {
        guard !repo.isReadOnly() else { return false }
        return performPush { repo, sync in
            try repo.gitPush(bookmark: bookmark, sync: sync)
        }
    }

    func upload(rev: String) {
        performPush { repo, sync in
            try repo.upload(revision: rev, sync: sync)
        }
    }

    func updateFromGerrit(rev: String) {
        performPush { repo, sync in
            try repo.updateFromGerrit(revision: rev, sync: sync)
        }
    }

    func deleteTagAndPush(name: String) {
        performPush { repo, sync in
            try repo.deleteTagAndPush(name: name, sync: sync)
        }
    }

    func gitPushTag(name: String) {
        performPush { repo, sync in
            try repo.gitPushTag(tag: name, sync: sync)
        }
    }

    func cancelPull() {
        pullSync?.cancel()
    }

    func cancelPush() {
        pushSync?.cancel()
    }

    func forgetStaleBookmarks() {
        performResult(
            undoable: { count in
                count > 0 ? Localized.Repo.forgotStaleBookmarks(count: Int(count)) : Localized.Repo.noStaleBookmarksFound
            },
            { try $0.forgetStaleBookmarks() }
        )
    }

    func openPR(bookmark: String) {
        guard !bookmark.isEmpty else { return }
        runRepoTask {
            try $0.pullRequestOpenUrl(bookmark: bookmark)
        } onSuccess: { viewModel, urlString in
            if let url = URL(string: urlString) {
                NSWorkspace.shared.open(url)
            } else {
                viewModel.info = urlString
            }
        }
    }

    private func handleFetchResult(_ result: FetchResult) {
        var msg = result.message
        if !result.abandonedChanges.isEmpty {
            msg += "\n\(Localized.Repo.syncAbandonedLanded(changes: result.abandonedChanges.joined(separator: ", ")))"
        }
        if !result.abandonedBookmarks.isEmpty {
            let names = result.abandonedBookmarks.joined(separator: ", ")
            msg += "\n\(Localized.Repo.syncAbandonedMerged(names: names))"
        }
        if !result.suggestAbandonBookmarks.isEmpty {
            let names = result.suggestAbandonBookmarks.joined(separator: ", ")
            msg += "\n\(Localized.Repo.syncConflictingMayBeMerged(names: names))"
        }
        info = msg
    }

    private func performPull(_ operation: @escaping @Sendable (JayJayRepo, JayJaySyncToken) throws -> FetchResult) {
        let sync = repo.syncToken()
        let started = performResult(
            gatedBy: RepoActionGate(
                state: \.isPullingInFlight,
                busyMessage: Localized.Repo.pullAlreadyInProgress
            ),
            onSuccess: { viewModel, result in
                viewModel.pullSync = nil
                viewModel.handleFetchResult(result)
            },
            onFailure: { viewModel, error in
                viewModel.pullSync = nil
                viewModel.presentSyncFailure(error, canceledMessage: Localized.Repo.pullCanceled)
            },
            { repo in try operation(repo, sync) }
        )
        if started {
            pullSync = sync
        }
    }

    @discardableResult
    private func performPush(_ operation: @escaping @Sendable (JayJayRepo, JayJaySyncToken) throws -> String) -> Bool {
        let sync = repo.syncToken()
        let started = performResult(
            selecting: nil,
            gatedBy: RepoActionGate(
                state: \.isPushingInFlight,
                busyMessage: Localized.Repo.pushAlreadyInProgress
            ),
            onSuccess: { viewModel, message in
                viewModel.pushSync = nil
                viewModel.info = message
            },
            onFailure: { viewModel, error in
                viewModel.pushSync = nil
                viewModel.presentSyncFailure(error, canceledMessage: Localized.Repo.pushCanceled)
            },
            { repo in try operation(repo, sync) }
        )
        if started {
            pushSync = sync
        }
        return started
    }

    @MainActor
    private func presentSyncFailure(_ error: any Error, canceledMessage: String) {
        if let jjError = error as? JayError, case .Canceled = jjError {
            info = canceledMessage
            // The remote phase may have landed before the cancel took effect.
            refresh()
        } else {
            present(error: error)
        }
    }
}
