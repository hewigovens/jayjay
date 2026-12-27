import JayJayCore
import JayJayDiffUI
import SwiftUI

extension ChangeDetailView {
    @ViewBuilder
    func fileContextMenu(for path: String) -> some View {
        let contextPaths = contextSelectionPaths(for: path)
        let contextHunks = contextPaths.compactMap { contextPath in
            detail.diff.first(where: { $0.path == contextPath })
        }
        let changedPaths = contextPaths.flatMap { contextPath in
            detail.diff.first(where: { $0.path == contextPath })?.changedPaths ?? [contextPath]
        }
        let includesSubmodulePlaceholder = contextHunks.contains { $0.isSubmodulePlaceholder }
        let includesUnreviewableFile = contextHunks.contains { $0.reviewIdentity.isEmpty }
        let isBatch = contextPaths.count > 1
        let reviewLabel = reviewActionLabel(for: contextPaths)

        if !isBatch {
            singleFileActions(path: path, isSubmodulePlaceholder: includesSubmodulePlaceholder)
        }

        if !includesSubmodulePlaceholder {
            if showsReviewMarks, !includesUnreviewableFile {
                Button(reviewLabel) {
                    applyReviewMarks(
                        paths: contextPaths,
                        reviewed: !contextPaths.allSatisfy(reviewedPaths.contains)
                    )
                }
                .keyboardShortcut("r", modifiers: [])
                Divider()
            }

            Button(splitActionLabel(for: contextPaths)) {
                splitRequest = SplitSheetRequest(paths: changedPaths)
            }
            .keyboardShortcut("s", modifiers: [])
            if !detail.info.isWorkingCopy {
                Button(moveToWorkingCopyActionLabel(for: contextPaths)) {
                    actions?.moveToWorkingCopy(rev: detailRevision, paths: changedPaths)
                }
            }
            if let movePayload = MoveFilesPayload.make(
                source: detail.info,
                isCompareMode: isCompareMode,
                hunks: contextHunks
            ) {
                Button(Localized.Menu.moveFilesIntoChange(count: movePayload.fileCount)) {
                    moveCoordinator?.openPicker(payload: .files(movePayload))
                }
                .keyboardShortcut("m", modifiers: [])
            }
            restoreActions(cardPaths: contextPaths, paths: changedPaths)
            if detail.info.isWorkingCopy {
                Button(deleteActionLabel(for: contextPaths), role: .destructive) {
                    actions?.deleteFiles(paths: contextPaths)
                }
            }
            Divider()
            Button(ignoreActionLabel(for: contextPaths)) {
                actions?.ignoreAndUntrack(paths: contextPaths)
            }
        }
    }

    @ViewBuilder
    func folderContextMenu(for folder: String) -> some View {
        let paths = filteredDiff.filter { $0.isReviewable && $0.path.hasPrefix("\(folder)/") }.map(\.path)
        if showsReviewMarks, !paths.isEmpty {
            Button(reviewActionLabel(for: paths)) { toggleReview(paths) }
        }
    }

    @ViewBuilder
    private func singleFileActions(path: String, isSubmodulePlaceholder: Bool) -> some View {
        Button(Localized.Menu.openIn(app: appSettings.externalEditor.title)) {
            appSettings.openInEditor(filePath: path, repoPath: repoPath)
        }
        .keyboardShortcut("o", modifiers: [])
        Button(Localized.Common.showIn(app: "Finder")) { showInFinder(path) }
            .keyboardShortcut("f", modifiers: [])
        Button(Localized.Menu.copyPath) {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(path, forType: .string)
        }
        .keyboardShortcut("c", modifiers: [])
        if !isSubmodulePlaceholder {
            Divider()
            Button(Localized.Menu.annotateBlame) { loadAnnotate(rev: detailRevision, path: path) }
                .keyboardShortcut("b", modifiers: [])
            Button(Localized.Menu.fileHistory) {
                windowManager?.openFileHistory(FileHistoryRequest(repoPath: repoPath, path: path))
            }
            .keyboardShortcut("h", modifiers: [])
            Divider()
        }
    }

    @ViewBuilder
    private func restoreActions(cardPaths: [String], paths: [String]) -> some View {
        if detail.info.parents.count > 1 {
            Menu(restoreActionLabel(for: cardPaths)) {
                ForEach(Array(detail.info.parents.enumerated()), id: \.offset) { index, parentId in
                    Button(Localized.Menu.parentNumbered(index: index + 1, id: String(parentId.prefix(8)))) {
                        actions?.restoreFiles(rev: detailRevision, from: parentId, paths: paths)
                    }
                }
            }
        } else {
            Button(restoreActionLabel(for: cardPaths)) {
                actions?.restoreFiles(rev: detailRevision, from: nil, paths: paths)
            }
        }
    }

    func moveFilesPayload(for path: String) -> MoveFilesPayload? {
        let contextPaths = contextSelectionPaths(for: path)
        let contextHunks = contextPaths.compactMap { contextPath in
            detail.diff.first(where: { $0.path == contextPath })
        }
        return MoveFilesPayload.make(
            source: detail.info,
            isCompareMode: isCompareMode,
            hunks: contextHunks
        )
    }

    func canEditWorkingCopyFile(_ hunk: DiffHunk) -> Bool {
        Self.canEditWorkingCopyFile(
            info: detail.info,
            isCompareMode: isCompareMode,
            hunk: hunk,
            hasConflict: conflictedPaths.contains(hunk.path)
        )
    }

    static func canEditWorkingCopyFile(
        info: ChangeInfo,
        isCompareMode: Bool,
        hunk: DiffHunk,
        hasConflict: Bool
    ) -> Bool {
        info.isWorkingCopy
            && !isCompareMode
            && !hasConflict
            && hunk.hunkType != .removed
            && hunk.projection == nil
    }

    private func splitActionLabel(for paths: [String]) -> String {
        Localized.Menu.splitFiles(count: paths.count)
    }

    private func moveToWorkingCopyActionLabel(for paths: [String]) -> String {
        Localized.Menu.moveFilesToWorkingCopy(count: paths.count)
    }

    private func restoreActionLabel(for paths: [String]) -> String {
        Localized.Menu.restoreFilesToParent(count: paths.count)
    }

    private func deleteActionLabel(for paths: [String]) -> String {
        Localized.Menu.deleteFilesFromDisk(count: paths.count)
    }

    private func ignoreActionLabel(for paths: [String]) -> String {
        Localized.Menu.ignoreUntrackFiles(count: paths.count)
    }

    private func reviewActionLabel(for paths: [String]) -> String {
        if paths.allSatisfy(reviewedPaths.contains) {
            return Localized.Menu.markFilesUnreviewed(count: paths.count)
        }
        return Localized.Menu.markFilesReviewed(count: paths.count)
    }

    /// Marks carry the fingerprints of a diff that has been viewed; a file marked straight from the list keeps a whole-file baseline.
    func applyReviewMarks(paths: [String], reviewed: Bool) {
        guard showsReviewMarks else { return }
        let selected = Set(paths)
        let files = detail.diff.compactMap { hunk -> ReviewFileQuery? in
            guard selected.contains(hunk.path), !hunk.reviewIdentity.isEmpty else { return nil }
            return ReviewFileQuery(path: hunk.path, identity: hunk.reviewIdentity, snapshot: reviewSnapshots[hunk.reviewSnapshotKey])
        }
        reviewStore.setFilesReviewed(changeId: reviewChangeId, files: files, reviewed: reviewed)
        if reviewed {
            collapsedFiles.formUnion(files.map(\.path))
        } else {
            collapsedFiles.subtract(paths)
        }
        applyKnownReviewRollups()
    }

    func showInFinder(_ path: String) {
        RepositoryActions.showInFinder(repoPath: repoPath, path: path)
        selectSingleFile(path)
    }

    func loadAnnotate(rev: String, path: String) {
        guard let repo else { return }
        paneMode = .annotate(lines: [], path: path)
        Task.detached {
            let result = Result { try repo.annotateFile(rev: rev, path: path) }
            await MainActor.run {
                guard case let .annotate(_, currentPath, _) = paneMode, currentPath == path else { return }
                switch result {
                    case let .success(lines):
                        paneMode = .annotate(lines: lines, path: path)
                    case let .failure(error):
                        paneMode = .annotate(lines: [], path: path, error: error.friendlyDescription)
                }
            }
        }
    }

    func loadConflictedPaths() {
        guard let repo, detail.info.hasConflict else {
            conflictedPaths = []
            return
        }
        let rev = detailRevision
        Task.detached {
            let paths = (try? repo.resolveList(rev: rev)) ?? []
            await MainActor.run {
                conflictedPaths = Set(paths)
            }
        }
    }
}

struct FileMoveDragModifier: ViewModifier {
    let isEnabled: Bool
    let fileName: String
    let makePayload: () -> MoveFilesPayload?
    let coordinator: MoveToChangeCoordinator?

    func body(content: Content) -> some View {
        if isEnabled {
            content.onDrag {
                guard let payload = makePayload() else {
                    return NSItemProvider()
                }
                coordinator?.beginDrag(payload: .files(payload))
                return MoveToChangeCoordinator.makeItemProvider()
            } preview: {
                FileMoveDragPreview(
                    coordinator: coordinator,
                    fileName: fileName,
                    makePayload: makePayload
                )
            }
        } else {
            content
        }
    }
}

private struct FileMoveDragPreview: View {
    let coordinator: MoveToChangeCoordinator?
    let fileName: String
    let makePayload: () -> MoveFilesPayload?

    var body: some View {
        let content = coordinator?.dragState?.payload.ghostContent
            ?? makePayload().map { MoveToChangePayload.files($0).ghostContent }
            ?? .forFiles(count: 1, singleFileName: fileName)
        MoveToChangeGhost(content)
    }
}
