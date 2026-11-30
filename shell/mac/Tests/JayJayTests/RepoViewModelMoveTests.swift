@testable import JayJay
import JayJayCore
import XCTest

@MainActor
final class RepoViewModelMoveTests: RepoViewModelTestCase {
    func testMoveFilesMovesFileIntoTargetChangeAndShowsUndoToast() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        let repoURL = URL(fileURLWithPath: viewModel.repoPath)

        try "base\n".write(to: repoURL.appending(path: "base.txt"), atomically: true, encoding: .utf8)
        try runJj(["describe", "-m", "target change"], in: viewModel.repoPath)
        try runJj(["new", "-m", "source change"], in: viewModel.repoPath)
        try "alpha\n".write(to: repoURL.appending(path: "alpha.txt"), atomically: true, encoding: .utf8)
        try "beta\n".write(to: repoURL.appending(path: "beta.txt"), atomically: true, encoding: .utf8)

        viewModel.refresh()
        try await waitUntil("graph loaded") {
            !viewModel.isRefreshingInFlight
                && viewModel.changes.contains { $0.description.hasPrefix("target change") }
                && viewModel.changes.contains { $0.description.hasPrefix("source change") }
        }

        let source = try XCTUnwrap(viewModel.changes.first { $0.description.hasPrefix("source change") })
        let target = try XCTUnwrap(viewModel.changes.first { $0.description.hasPrefix("target change") })

        viewModel.moveFiles(
            from: source.selectionRevision,
            into: target.selectionRevision,
            paths: ["alpha.txt"],
            toastMessage: Localized.Repo.movedFileInto(file: "alpha.txt", destination: "target change")
        )
        try await waitUntil("move files finished") {
            viewModel.pendingMutations == 0 && !viewModel.isRefreshingInFlight && viewModel.actionNotice != nil
        }

        XCTAssertNil(viewModel.error)
        XCTAssertEqual(
            viewModel.actionNotice?.message,
            Localized.Repo.movedFileInto(file: "alpha.txt", destination: "target change")
        )
        XCTAssertNotNil(viewModel.actionNotice?.undoOperationId)

        let updatedSource = try XCTUnwrap(viewModel.changes.first { $0.changeId.id == source.changeId.id })
        let updatedTarget = try XCTUnwrap(viewModel.changes.first { $0.changeId.id == target.changeId.id })
        let sourcePaths = try viewModel.repo.showSummary(rev: updatedSource.selectionRevision).diff.map(\.path)
        let targetPaths = try viewModel.repo.showSummary(rev: updatedTarget.selectionRevision).diff.map(\.path)
        XCTAssertEqual(sourcePaths, ["beta.txt"])
        XCTAssertEqual(targetPaths, ["alpha.txt", "base.txt"])
    }

    func testMoveDiffSelectionMovesSelectedLinesIntoTargetChange() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        let repoURL = URL(fileURLWithPath: viewModel.repoPath)

        try "line 1\n".write(to: repoURL.appending(path: "notes.txt"), atomically: true, encoding: .utf8)
        try runJj(["describe", "-m", "target change"], in: viewModel.repoPath)
        try runJj(["new", "-m", "source change"], in: viewModel.repoPath)
        try "line 1\nkeep in source\nmove to target\n".write(
            to: repoURL.appending(path: "notes.txt"),
            atomically: true,
            encoding: .utf8
        )

        viewModel.refresh()
        try await waitUntil("graph loaded") {
            !viewModel.isRefreshingInFlight
                && viewModel.changes.contains { $0.description.hasPrefix("target change") }
                && viewModel.changes.contains { $0.description.hasPrefix("source change") }
        }

        let source = try XCTUnwrap(viewModel.changes.first { $0.description.hasPrefix("source change") })
        let target = try XCTUnwrap(viewModel.changes.first { $0.description.hasPrefix("target change") })
        let diff = try viewModel.repo.showFile(rev: source.selectionRevision, path: "notes.txt")
        let computed = computeDiffEditFile(
            path: "notes.txt",
            oldContent: diff.oldContent ?? "",
            newContent: diff.newContent ?? "",
            ignoreWhitespace: false,
            highlight: false
        )
        let fullLine = try XCTUnwrap(computed.changedLines.last)
        let selection = DiffEditFileSelection(
            path: "notes.txt",
            oldPath: diff.oldPath,
            oldContent: diff.oldContent,
            newContent: diff.newContent,
            hunkType: diff.hunkType,
            lineRanges: diffEditRanges(lines: [fullLine])
        )

        viewModel.moveDiffSelection(
            from: source.selectionRevision,
            into: target.selectionRevision,
            selections: [selection],
            ignoreWhitespace: false,
            toastMessage: Localized.Repo.movedLinesInto(count: 1, destination: "target change")
        )
        try await waitUntil("move diff selection finished") {
            viewModel.pendingMutations == 0 && !viewModel.isRefreshingInFlight && viewModel.actionNotice != nil
        }

        XCTAssertNil(viewModel.error)
        let updatedSource = try XCTUnwrap(viewModel.changes.first { $0.changeId.id == source.changeId.id })
        let updatedTarget = try XCTUnwrap(viewModel.changes.first { $0.changeId.id == target.changeId.id })
        let sourceDiff = try viewModel.repo.showFile(rev: updatedSource.selectionRevision, path: "notes.txt")
        let targetDiff = try viewModel.repo.showFile(rev: updatedTarget.selectionRevision, path: "notes.txt")
        XCTAssertEqual(targetDiff.newContent, "line 1\nmove to target\n")
        XCTAssertEqual(sourceDiff.oldContent, "line 1\nmove to target\n")
        XCTAssertEqual(sourceDiff.newContent, "line 1\nkeep in source\nmove to target\n")
    }
}
