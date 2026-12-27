import Foundation
import JayJayCore

extension RepoViewModel {
    /// `from` names the parent of a merge to take the files from; `rev` is always the change that is rewritten.
    func restoreFiles(rev: String, from: String?, paths: [String]) {
        perform(selecting: rev, undoable: Localized.Repo.restoredFiles(count: paths.count)) {
            try $0.restoreFiles(rev: rev, from: from, paths: paths)
        }
    }

    func deleteFiles(paths: [String]) {
        perform(undoable: Localized.Repo.deletedFiles(count: paths.count)) { try $0.deleteFiles(paths: paths) }
    }

    func ignoreAndUntrack(paths: [String]) {
        perform(selecting: nil) { try $0.ignoreAndUntrack(paths: paths) }
    }

    func split(rev: String, paths: [String], message: String = "", parallel: Bool = false) {
        perform {
            try $0.split(rev: rev, paths: paths, message: message, parallel: parallel)
        }
    }

    func moveToWorkingCopy(rev: String, paths: [String]) {
        perform { try $0.moveToWorkingCopy(rev: rev, paths: paths) }
    }

    func moveFiles(from: String, into: String, paths: [String], toastMessage: String) {
        perform(selecting: nil, undoable: toastMessage) {
            try $0.moveFiles(from: from, into: into, paths: paths)
        }
    }

    func moveDiffSelection(
        from: String,
        into: String,
        selections: [DiffEditFileSelection],
        ignoreWhitespace: Bool,
        toastMessage: String
    ) {
        perform(selecting: nil, undoable: toastMessage) {
            try $0.moveDiffSelection(
                from: from,
                into: into,
                selections: selections,
                ignoreWhitespace: ignoreWhitespace
            )
        }
    }

    func applyDiffSelection(
        rev: String,
        destination: DiffEditDestination,
        selections: [DiffEditFileSelection],
        message: String,
        ignoreWhitespace: Bool
    ) {
        // Abandoning lines from a leaf @ rewrites only that commit, so the cheap in-place row patch is safe; any other rev (or @ mid-stack) rebases descendants and needs the full refresh.
        if destination == .removeFromSource, Self.canPatchWorkingCopyRowInPlace(rev: rev, changes: changes) {
            abandonWorkingCopySelection(rev: rev, selections: selections, ignoreWhitespace: ignoreWhitespace)
            return
        }
        perform(selecting: rev) {
            try $0.applyDiffSelection(
                rev: rev,
                destination: destination,
                selections: selections,
                message: message,
                ignoreWhitespace: ignoreWhitespace
            )
        }
    }

    /// True when rev is the working copy and @ has no children in the loaded graph, so a removeFromSource rewrite cannot move any other row.
    static func canPatchWorkingCopyRowInPlace(rev: String, changes: [ChangeInfo]) -> Bool {
        guard let workingCopy = changes.first(where: \.isWorkingCopy) else { return false }
        let revIsWorkingCopy = rev == "@" || rev == workingCopy.changeId.id || rev == workingCopy.commitId.id
        let isLeaf = !changes.contains { $0.parents.contains(workingCopy.commitId.id) }
        return revIsWorkingCopy && isLeaf
    }

    private func abandonWorkingCopySelection(
        rev: String,
        selections: [DiffEditFileSelection],
        ignoreWhitespace: Bool
    ) {
        lastInternalMutationAt = Date()
        runRepoTask {
            try $0.applyDiffSelection(
                rev: rev,
                destination: .removeFromSource,
                selections: selections,
                message: "",
                ignoreWhitespace: ignoreWhitespace
            )
            // The mutation already updated @; reload only this change's detail.
            let detail = try Self.loadSummaryWithConflicts(
                repo: $0,
                rev: rev
            )
            return (detail, StatusBarSnapshot.load(from: $0))
        } onSuccess: { viewModel, result in
            let (detail, statusBar) = result
            // An older refresh must not overwrite the detail this mutation just loaded.
            viewModel.refreshTask?.cancel()
            viewModel.refreshTask = nil
            viewModel.isRefreshingInFlight = false
            viewModel.successActionSignal += 1
            viewModel.applySingleSelectedChange(detail)
            viewModel.apply(statusBar)
            // Patch the @ row in place (no descendants → edges unchanged) instead of a full log rebuild.
            if let index = viewModel.graphEntries.firstIndex(where: { $0.change.isWorkingCopy }) {
                var entries = viewModel.graphEntries
                entries[index] = GraphEntry(change: detail.info, edges: entries[index].edges)
                viewModel.setGraph(entries)
            }
            viewModel.resumePendingBackgroundRefresh()
        }
    }

    func resolveUseOurs(rev: String, path: String) {
        perform(selecting: rev) { try $0.resolveUseOurs(rev: rev, path: path) }
    }

    func resolveInEditor(rev: String, path: String, tool: String) {
        perform(selecting: rev) { try $0.resolveWithTool(rev: rev, path: path, tool: tool) }
    }

    func resolveWithMergeEditor(rev: String, path: String) {
        perform(selecting: rev) { try $0.resolveWithMergeEditor(rev: rev, path: path) }
    }

    func applyConflictEditor(
        rev: String,
        data: ConflictEditorData,
        content: String,
        completion: @escaping @MainActor (String?) -> Void
    ) {
        lastInternalMutationAt = Date()
        runRepoTask {
            try $0.applyConflictEditor(rev: rev, data: data, content: content)
        } onSuccess: { viewModel, _ in
            viewModel.successActionSignal += 1
            completion(nil)
            viewModel.refresh(selecting: rev)
        } onFailure: { _, error in
            completion(error.friendlyDescription)
        }
    }

    func applyWorkingCopyFileEditor(
        data: FileEditorData,
        content: String,
        completion: @escaping @MainActor (Bool) -> Void
    ) {
        lastInternalMutationAt = Date()
        runRepoTask {
            try $0.applyWorkingCopyFileEditor(data: data, content: content)
        } onSuccess: { viewModel, _ in
            viewModel.successActionSignal += 1
            completion(true)
            viewModel.refresh(selecting: "@")
        } onFailure: { viewModel, error in
            viewModel.present(error: error)
            completion(false)
        }
    }

    func resolveUseTheirs(rev: String, path: String) {
        perform(selecting: rev) { try $0.resolveUseTheirs(rev: rev, path: path) }
    }
}
