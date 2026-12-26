@testable import JayJay
import JayJayCore
import XCTest

@MainActor
final class RepoViewModelTests: RepoViewModelTestCase {
    func testApplyingSingleSelectionClearsMultiSelectionAndComparison() throws {
        let viewModel = try XCTUnwrap(viewModel)
        let detail = try viewModel.repo.showSummary(rev: "@")
        viewModel.selectedChangeIds = ["first", "second"]
        viewModel.comparison = Comparison(fromId: "first", toId: "second", display: nil)

        viewModel.applySingleSelectedChange(detail)

        XCTAssertEqual(viewModel.selectedChangeIds, [detail.info.selectionRevision])
        XCTAssertNil(viewModel.comparison)
    }

    func testGraphGenerationAdvancesOnlyWhenTheGraphActuallyChanges() throws {
        let viewModel = try XCTUnwrap(viewModel)
        let graph = try viewModel.repo.logGraph(revset: "all()")
        viewModel.setGraph(graph)
        let generation = viewModel.graphGeneration

        viewModel.setGraph(graph)
        XCTAssertEqual(viewModel.graphGeneration, generation)

        try viewModel.repo.newChange(parent: "@", message: "another")
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        XCTAssertGreaterThan(viewModel.graphGeneration, generation)
    }

    func testCommitBoxVisibilityFollowsSavedDescriptionAndUnsavedDraft() throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.applyWorkingCopy(changeId: "same", description: "")
        XCTAssertTrue(viewModel.showsWorkingCopyDraft)

        viewModel.commitSummaryDraft = "Local draft"
        viewModel.applyWorkingCopy(changeId: "same", description: "External description\n")
        XCTAssertTrue(viewModel.showsWorkingCopyDraft)

        viewModel.commitSummaryDraft = "External description"
        XCTAssertFalse(viewModel.showsWorkingCopyDraft)
    }

    func testDraftSurvivesMoveToEmptyWorkingCopy() throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.applyWorkingCopy(changeId: "old", description: "")
        viewModel.commitSummaryDraft = "Typed summary"
        viewModel.commitDescriptionDraft = "Typed details"

        viewModel.applyWorkingCopy(changeId: "new", description: "")

        XCTAssertEqual(viewModel.commitSummaryDraft, "Typed summary")
        XCTAssertEqual(viewModel.commitDescriptionDraft, "Typed details")
    }

    func testTypedDraftSurvivesMoveToDescribedWorkingCopy() throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.applyWorkingCopy(changeId: "old", description: "")
        viewModel.commitSummaryDraft = "Typed summary"
        viewModel.commitDescriptionDraft = "Typed details"

        viewModel.applyWorkingCopy(
            changeId: "new",
            description: "Incoming summary\n\nIncoming details"
        )

        XCTAssertEqual(viewModel.commitSummaryDraft, "Typed summary")
        XCTAssertEqual(viewModel.commitDescriptionDraft, "Typed details")
    }

    func testCleanBoxFollowsDescribedWorkingCopy() throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.applyWorkingCopy(changeId: "old", description: "")

        viewModel.applyWorkingCopy(
            changeId: "new",
            description: "Incoming summary\n\nIncoming details"
        )

        XCTAssertEqual(viewModel.commitSummaryDraft, "Incoming summary")
        XCTAssertEqual(viewModel.commitDescriptionDraft, "Incoming details")
    }

    func testCleanBoxFollowsExternalDescriptionChange() throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.applyWorkingCopy(changeId: "same", description: "Original")

        viewModel.applyWorkingCopy(
            changeId: "same",
            description: "Updated summary\n\nUpdated details"
        )

        XCTAssertEqual(viewModel.commitSummaryDraft, "Updated summary")
        XCTAssertEqual(viewModel.commitDescriptionDraft, "Updated details")
    }

    func testCleanBoxClearsWhenWorkingCopyMovesToEmptyChange() throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.applyWorkingCopy(changeId: "old", description: "Described summary\n\nDescribed details")

        viewModel.applyWorkingCopy(changeId: "new", description: "")

        XCTAssertEqual(viewModel.commitSummaryDraft, "")
        XCTAssertEqual(viewModel.commitDescriptionDraft, "")
    }

    func testCommitReportsFailureAndPreservesTheDraft() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        _ = try runJj(["config", "set", "--repo", #"revset-aliases."immutable_heads()""#, "@"], in: viewModel.repoPath)
        viewModel.commitSummaryDraft = "Keep this draft"

        let committed = await viewModel.commit(message: viewModel.commitSummaryDraft)

        XCTAssertFalse(committed)
        XCTAssertNotNil(viewModel.error)
        XCTAssertEqual(viewModel.commitSummaryDraft, "Keep this draft")
    }

    func testSuccessfulCommitReturnsAfterCreatingTheNewWorkingCopy() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        let committed = await viewModel.commit(message: "Saved from editor")

        XCTAssertTrue(committed)
        XCTAssertEqual(try viewModel.repo.showSummary(rev: "@-").info.description, "Saved from editor")
        XCTAssertEqual(try viewModel.repo.showSummary(rev: "@").info.description, "")
    }

    func testCommitWithAnotherMessageKeepsATypedDraft() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.applyWorkingCopy(changeId: "same", description: "Saved description\n")
        viewModel.commitSummaryDraft = "Typed draft"

        let committed = await viewModel.commit(message: "Saved description\n")

        XCTAssertTrue(committed)
        XCTAssertEqual(viewModel.commitSummaryDraft, "Typed draft")
    }

    func testASecondCommitIsRefusedWhileOneIsInFlight() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        async let first = viewModel.commit(message: "Only once")
        async let second = viewModel.commit(message: "Only once")

        let outcomes = await [first, second]

        XCTAssertEqual(outcomes.filter(\.self).count, 1)
        XCTAssertEqual(try viewModel.repo.showSummary(rev: "@--").info.description, "")
    }

    func testNewChangeClearsCommitBox() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.commitSummaryDraft = "Previous summary"
        viewModel.commitDescriptionDraft = "Previous details"
        let previousSignal = viewModel.successActionSignal

        viewModel.newChange(parent: "@")

        try await waitUntil("the new change succeeds") { viewModel.successActionSignal != previousSignal }
        XCTAssertGreaterThan(viewModel.successActionSignal, previousSignal)
        XCTAssertEqual(viewModel.commitSummaryDraft, "")
        XCTAssertEqual(viewModel.commitDescriptionDraft, "")
    }

    func testKeyboardSelectionLoadsTheChangeTheKeySettlesOn() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.applySingleSelectedChange(viewModel.repo.showSummary(rev: "@"))
        viewModel.select(changeId: "root()", coalescing: true)
        viewModel.select(changeId: "@", coalescing: true)
        XCTAssertEqual(viewModel.selectedChangeId, "@")
        XCTAssertNotNil(viewModel.selectedChange, "keyboard navigation should retain the current detail while coalescing")

        for _ in 0 ..< 200 where viewModel.selectedChangeId == "@" {
            try await Task.sleep(for: .milliseconds(20))
        }
        let detail = try XCTUnwrap(viewModel.selectedChange)
        XCTAssertTrue(detail.info.isWorkingCopy, "the earlier root() load must not win over the settled selection")
        XCTAssertEqual(viewModel.selectedChangeId, detail.info.selectionRevision)
    }

    func testNormalSelectionRetainsDetailWhileLoading() throws {
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.applySingleSelectedChange(viewModel.repo.showSummary(rev: "@"))

        viewModel.select(changeId: "root()", coalescing: false)

        XCTAssertNotNil(viewModel.selectedChange)
    }

    func testNonConsecutiveSelectionComparesOutermostChanges() throws {
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.repo.newChange(parent: "@", message: "middle")
        try viewModel.repo.newChange(parent: "@", message: "newest")
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        XCTAssertGreaterThanOrEqual(viewModel.changes.count, 3)
        guard viewModel.changes.count >= 3 else { return }

        let newest = viewModel.changes[0]
        let oldest = viewModel.changes[2]
        let first = newest.selectionRevision
        let third = oldest.selectionRevision
        viewModel.selectedChangeId = first
        viewModel.selectedChangeIds = [first]
        viewModel.evolog = EvologState(rev: first, entries: [])
        viewModel.prInfo = PrInfo(
            number: 7,
            state: .open,
            title: "Previous change",
            url: "https://example.com/pr/7",
            checks: .none
        )
        let prFetchTask = Task<Void, Never> { _ = try? await Task.sleep(for: .seconds(30)) }
        viewModel.prFetchTask = prFetchTask

        viewModel.updateSelection(changeId: third, click: .toggle)

        XCTAssertEqual(viewModel.selectedChangeIds, [first, third])
        XCTAssertEqual(viewModel.selectedChangeId, third)
        XCTAssertEqual(viewModel.comparison?.fromId, oldest.commitId.id)
        XCTAssertEqual(viewModel.comparison?.toId, newest.commitId.id)
        XCTAssertEqual(viewModel.comparison?.display?.title, "Comparing")
        XCTAssertTrue(viewModel.canReverseCompare)
        XCTAssertNil(viewModel.evolog)
        XCTAssertNil(viewModel.prInfo)
        XCTAssertNil(viewModel.prFetchTask)
        XCTAssertTrue(prFetchTask.isCancelled)

        viewModel.showEvolog(rev: third)
        XCTAssertNil(viewModel.comparison, "a version diff replaces the compare instead of hiding under it")
        XCTAssertEqual(viewModel.evolog?.rev, third)
    }

    func testTwoRevisionSelectionFallsBackWhenCombinedDiffIsUnavailable() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.setBackgroundRefreshSuspended(true)
        let path = viewModel.repoPath
        try viewModel.repo.newChange(parent: "@", message: "left")
        try "left\n".write(toFile: path + "/left.txt", atomically: true, encoding: .utf8)
        try viewModel.repo.newChange(parent: "@-", message: "right")
        try "right\n".write(toFile: path + "/right.txt", atomically: true, encoding: .utf8)
        _ = try runJj(["new", "@", "subject(\"left\")", "-m", "merge"], in: path)
        try viewModel.repo.newChange(parent: "@", message: "after merge")
        try "after merge\n".write(toFile: path + "/after.txt", atomically: true, encoding: .utf8)
        try viewModel.repo.refreshWorkingCopy()

        for revset in [
            "subject(\"left\") | subject(\"right\")",
            "subject(\"merge\") | subject(\"after merge\")"
        ] {
            try viewModel.setGraph(viewModel.repo.logGraph(revset: revset))
            XCTAssertEqual(viewModel.changes.count, 2)
            let newest = try XCTUnwrap(viewModel.changes.first)
            let oldest = try XCTUnwrap(viewModel.changes.last)
            XCTAssertFalse(viewModel.hasCombinedDiff(commitIds: [newest.commitId.id, oldest.commitId.id]))
            try viewModel.applySingleSelectedChange(viewModel.repo.showSummary(rev: newest.commitId.id))

            viewModel.updateSelection(changeId: oldest.selectionRevision, click: .toggle)

            XCTAssertEqual(viewModel.comparison?.fromId, oldest.commitId.id)
            XCTAssertEqual(viewModel.comparison?.toId, newest.commitId.id)
            XCTAssertEqual(viewModel.selectedChangeIds, [newest.selectionRevision, oldest.selectionRevision])
            XCTAssertEqual(viewModel.selectedChangeId, oldest.selectionRevision)
            XCTAssertEqual(viewModel.comparison?.display?.isCombinedSelection, false)
            XCTAssertTrue(viewModel.canReverseCompare)
            try await waitUntil("the comparison loads") { viewModel.repoTasks.isEmpty }
            XCTAssertNil(viewModel.error)
            let detail = try XCTUnwrap(viewModel.selectedChange)
            XCTAssertFalse(detail.diff.isEmpty)

            viewModel.reverseCompare()
            try await waitUntil("the reversed comparison loads") { viewModel.repoTasks.isEmpty }
            XCTAssertEqual(viewModel.comparison?.fromId, newest.commitId.id)
            XCTAssertEqual(viewModel.comparison?.toId, oldest.commitId.id)
            XCTAssertNil(viewModel.error)
        }
    }

    func testTheLoadedChangeStopsCountingOnceTheSelectionMovesOn() throws {
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.repo.newChange(parent: "@", message: "newest")
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        let selected = viewModel.changes.prefix(2).map(\.selectionRevision)
        try viewModel.applySingleSelectedChange(viewModel.repo.showSummary(rev: selected[0]))
        XCTAssertTrue(viewModel.showsLoadedSingleChange)

        viewModel.selectedChangeId = selected[1]
        XCTAssertFalse(viewModel.showsLoadedSingleChange, "the next change is still loading")

        viewModel.selectedChangeId = selected[0]
        viewModel.selectedChangeIds = selected
        XCTAssertFalse(viewModel.showsLoadedSingleChange, "several changes are selected")
    }

    func testRemovingNonPrimarySelectionPreservesPrimary() throws {
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.repo.newChange(parent: "@", message: "middle")
        try viewModel.repo.newChange(parent: "@", message: "newest")
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        XCTAssertGreaterThanOrEqual(viewModel.changes.count, 3)
        guard viewModel.changes.count >= 3 else { return }
        let selected = viewModel.changes.prefix(3).map(\.selectionRevision)
        viewModel.selectedChangeIds = selected
        viewModel.selectedChangeId = selected[2]

        viewModel.updateSelection(changeId: selected[1], click: .toggle)

        XCTAssertEqual(viewModel.selectedChangeIds, [selected[0], selected[2]])
        XCTAssertEqual(viewModel.selectedChangeId, selected[2])
    }

    func testRangeSelectionKeepsItsAnchorAcrossRepeatedExtensions() throws {
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.repo.newChange(parent: "@", message: "middle")
        try viewModel.repo.newChange(parent: "@", message: "newest")
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        XCTAssertGreaterThanOrEqual(viewModel.changes.count, 3)
        guard viewModel.changes.count >= 3 else { return }
        let revisions = viewModel.changes.prefix(3).map(\.selectionRevision)
        viewModel.selectedChangeId = revisions[2]
        viewModel.selectedChangeIds = [revisions[2]]
        viewModel.selectedChangeAnchorId = revisions[2]

        viewModel.updateSelection(changeId: revisions[0], click: .extend)
        viewModel.updateSelection(changeId: revisions[1], click: .extend)

        XCTAssertEqual(viewModel.selectedChangeIds, [revisions[1], revisions[2]])
        XCTAssertEqual(viewModel.selectedChangeId, revisions[1])
        XCTAssertEqual(viewModel.selectedChangeAnchorId, revisions[2])
        XCTAssertEqual(viewModel.comparison?.display?.isCombinedSelection, true)
    }

    func testBatchSquashRetainsDivergentDestinationSelection() async throws {
        let repoPath = try XCTUnwrap(viewModel?.repoPath)
        viewModel = nil
        let baseOp = try runJj(
            ["op", "log", "--no-graph", "--limit", "1", "-T", "id"],
            in: repoPath
        )
        _ = try runJj(["describe", "-m", "oldest left"], in: repoPath)
        _ = try runJj(
            ["--at-op", baseOp, "describe", "-m", "oldest right"],
            in: repoPath
        )
        _ = try runJj(["new", "-m", "newest", "@"], in: repoPath)

        viewModel = try RepoViewModel(path: repoPath)
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        let newest = try XCTUnwrap(
            viewModel.changes.first {
                $0.description.trimmingCharacters(in: .whitespacesAndNewlines) == "newest"
            }
        )
        let destination = try XCTUnwrap(
            viewModel.changes.first { newest.parents.contains($0.commitId.id) }
        )
        XCTAssertTrue(destination.isDivergent)
        let destinationChangeId = destination.changeId.id
        let untouchedSibling = try XCTUnwrap(
            viewModel.changes.first {
                $0.changeId.id == destinationChangeId && $0.commitId.id != destination.commitId.id
            }
        )

        viewModel.squash(revs: [newest.selectionRevision, destination.selectionRevision])

        try await waitUntil("the squash finishes") {
            !viewModel.isRefreshingInFlight && viewModel.successActionSignal != 0
        }
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(viewModel.selectedChange?.info.changeId.id, destinationChangeId)
        XCTAssertNotEqual(
            viewModel.selectedChange?.info.commitId.id,
            untouchedSibling.commitId.id,
            "selection must land on the squashed-into sibling, not the untouched one"
        )
    }

    func testDuplicateSelectsTheCopyAndAbandonSelectsTheParent() async throws {
        let repoPath = try XCTUnwrap(viewModel?.repoPath)
        viewModel = nil
        _ = try runJj(["describe", "-m", "base"], in: repoPath)
        _ = try runJj(["new", "-m", "target"], in: repoPath)
        _ = try runJj(["new", "-m", "top"], in: repoPath)
        _ = try runJj(["new"], in: repoPath)

        viewModel = try RepoViewModel(path: repoPath)
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        let base = try viewModel.repo.showSummary(rev: "subject(exact:base)").info
        let target = try viewModel.repo.showSummary(rev: "subject(exact:target)").info
        let top = try viewModel.repo.showSummary(rev: "subject(exact:top)").info

        viewModel.duplicate(rev: target.changeId.id)
        try await waitUntil("the duplicate finishes") {
            !viewModel.isRefreshingInFlight && viewModel.successActionSignal != 0
        }
        let copy = try XCTUnwrap(viewModel.selectedChange?.info)
        XCTAssertNotEqual(copy.changeId.id, target.changeId.id)
        XCTAssertEqual(copy.description.trimmingCharacters(in: .whitespacesAndNewlines), "target")

        let signal = viewModel.successActionSignal
        viewModel.abandon(rev: copy.changeId.id)
        try await waitUntil("the abandon finishes") {
            !viewModel.isRefreshingInFlight && viewModel.successActionSignal != signal
        }
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(viewModel.selectedChange?.info.changeId.id, base.changeId.id)

        let abandonSignal = viewModel.successActionSignal
        viewModel.abandon(revs: [top.changeId.id, base.changeId.id])
        try await waitUntil("the batch abandon finishes") {
            !viewModel.isRefreshingInFlight && viewModel.successActionSignal != abandonSignal
        }
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(viewModel.selectedChange?.info.changeId.id, target.changeId.id, "the parent between two abandoned changes is rewritten")
    }

    func testEvologRestoreRunsOnceAtATimeAndReloadsTheEvolog() async throws {
        let repoPath = try XCTUnwrap(viewModel?.repoPath)
        viewModel = nil
        let file = URL(fileURLWithPath: repoPath).appendingPathComponent("restore.txt")
        try "v1\n".write(to: file, atomically: true, encoding: .utf8)
        _ = try runJj(["describe", "-m", "restore target"], in: repoPath)
        try "v2\n".write(to: file, atomically: true, encoding: .utf8)
        _ = try runJj(["st"], in: repoPath)

        viewModel = try RepoViewModel(path: repoPath)
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.showEvolog(rev: "@")
        try await waitUntil("the evolog loads") { viewModel.evolog?.entries != nil }
        let entries = try XCTUnwrap(viewModel.evolog?.entries)
        let v1 = try XCTUnwrap(entries.first {
            (try? viewModel.repo.fileContent(rev: $0.commitId.id, path: "restore.txt")) == "v1\n"
        })

        viewModel.restoreEvologVersion(v1.commitId.id)
        viewModel.restoreEvologVersion(v1.commitId.id)
        XCTAssertEqual(viewModel.info, "A version is already being restored")

        try await waitUntil("the evolog reloads with the restored version") {
            (viewModel.evolog?.entries?.count ?? 0) > entries.count
        }
        XCTAssertEqual(try String(contentsOf: file, encoding: .utf8), "v1\n")
        XCTAssertEqual(try runJj(["log", "--no-graph", "-r", "divergent()", "-T", "change_id"], in: repoPath), "")
    }

    func testEvologFollowsANewSnapshotOfItsChange() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.refresh(isAutoTriggered: false)
        try await waitUntil("the first load finishes") { viewModel.selectedChange != nil && !viewModel.isRefreshingInFlight }
        try viewModel.showEvolog(rev: XCTUnwrap(viewModel.selectedChangeId))
        try await waitUntil("the evolog loads") { viewModel.evolog?.entries != nil }
        let before = viewModel.evolog?.entries?.first?.commitId.id
        try viewModel.showEvolog(rev: XCTUnwrap(viewModel.selectedChangeId))
        XCTAssertNotNil(viewModel.evolog?.entries, "Showing the evolution already on screen dropped its versions")

        let file = URL(fileURLWithPath: viewModel.repoPath).appendingPathComponent("new.txt")
        try "new\n".write(to: file, atomically: true, encoding: .utf8)
        viewModel.refresh(isAutoTriggered: false)

        try await waitUntil("the evolog shows the new version") {
            let latest = viewModel.evolog?.entries?.first?.commitId.id
            return latest != before && latest == viewModel.selectedChange?.info.commitId.id
        }
    }

    func testBookmarkRevealPicksTheDivergentVersionTheBookmarkNames() throws {
        let repoPath = try XCTUnwrap(viewModel?.repoPath)
        viewModel = nil
        _ = try runJj(["describe", "-m", "base"], in: repoPath)
        _ = try runJj(["new", "-m", "target"], in: repoPath)
        let target = try runJj(["log", "--no-graph", "-r", "@", "-T", "change_id"], in: repoPath)
        _ = try runJj(["new"], in: repoPath)
        let operation = try runJj(["op", "log", "--no-graph", "-n", "1", "-T", "id"], in: repoPath)
        _ = try runJj(["describe", "-r", target, "-m", "version a"], in: repoPath)
        _ = try runJj(["--at-op", operation, "describe", "-r", target, "-m", "version b"], in: repoPath)
        _ = try runJj(["bookmark", "create", "a", "-r", "subject(exact:\"version a\")"], in: repoPath)
        _ = try runJj(["bookmark", "create", "b", "-r", "subject(exact:\"version b\")"], in: repoPath)

        viewModel = try RepoViewModel(path: repoPath)
        let viewModel = try XCTUnwrap(viewModel)
        let versionB = try XCTUnwrap(viewModel.repo.logGraph(revset: "all()").map(\.change).first {
            $0.description.trimmingCharacters(in: .whitespacesAndNewlines) == "version b"
        })
        XCTAssertTrue(versionB.isDivergent)
        let headB = try XCTUnwrap(bookmarkFilterTargets(bookmarks: viewModel.repo.listBookmarks()).first { $0.name == "b" }).head

        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        XCTAssertEqual(viewModel.visibleRevision(of: headB), versionB.commitId.id)

        try viewModel.setGraph(viewModel.repo.logGraph(revset: "subject(exact:\"version a\")"))
        XCTAssertNil(viewModel.visibleRevision(of: headB), "the other divergent version is not the bookmark's change")
    }

    func testSelectionDropRebasesEverySelectedChange() async throws {
        let repoPath = try XCTUnwrap(viewModel?.repoPath)
        viewModel = nil
        _ = try runJj(["describe", "-m", "base"], in: repoPath)
        _ = try runJj(["new", "-m", "first"], in: repoPath)
        _ = try runJj(["new", "-m", "second"], in: repoPath)
        _ = try runJj(["new", "-m", "destination", "subject(exact:base)"], in: repoPath)

        viewModel = try RepoViewModel(path: repoPath)
        let viewModel = try XCTUnwrap(viewModel)
        let find = { (subject: String) in
            try viewModel.repo.logGraph(revset: "all()").map(\.change).first {
                $0.description.trimmingCharacters(in: .whitespacesAndNewlines) == subject
            }
        }
        let first = try XCTUnwrap(find("first"))
        let second = try XCTUnwrap(find("second"))
        let destination = try XCTUnwrap(find("destination"))
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        let request = DAGRebaseRequest(
            sourceRev: second.selectionRevision,
            sourceChangeId: second.changeId.id,
            sourceCommitId: second.commitId.id,
            sourceLabel: "2 changes",
            destRev: destination.selectionRevision,
            destChangeId: destination.changeId.id,
            destCommitId: destination.commitId.id,
            destLabel: "destination",
            selectionCommitIds: [second.commitId.id, first.commitId.id]
        )

        viewModel.rebase(request: request)
        try await waitUntil("the rebase finishes") { viewModel.actionNotice != nil }
        let message = viewModel.actionNotice?.message

        XCTAssertEqual(message, "Rebased 2 changes onto destination.")
        let movedFirst = try XCTUnwrap(find("first"))
        XCTAssertEqual(movedFirst.parents, [destination.commitId.id])
        XCTAssertEqual(try XCTUnwrap(find("second")).parents, [movedFirst.commitId.id])

        viewModel.actionNotice = nil
        viewModel.rebase(.selection([second.changeId.id, first.changeId.id], onto: destination.changeId.id, destLabel: "destination"))
        try await waitUntil("the repeated rebase finishes") { viewModel.actionNotice != nil }
        XCTAssertEqual(viewModel.actionNotice?.message, "2 changes are already on destination.")
    }

    func testRebaseOntoTrunkSaysSoWhenTheChangeIsAlreadyThere() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        try viewModel.repo.describe(rev: "@", message: "work")
        let work = try viewModel.repo.showSummary(rev: "@").info

        viewModel.rebase(.ontoTrunk(work, trunkName: "main"))
        try await waitUntil("the rebase finishes") { viewModel.actionNotice != nil }
        let feedback = viewModel.actionNotice

        XCTAssertEqual(feedback?.message, "work is already on main.")
        XCTAssertNil(feedback?.undoOperationId, "nothing moved, so there is nothing to undo")
        XCTAssertEqual(try viewModel.repo.showSummary(rev: "@").info.commitId.id, work.commitId.id)
    }

    func testSelectionDropReportsConflictsOutsideTheDraggedChange() async throws {
        let repoPath = try XCTUnwrap(viewModel?.repoPath)
        viewModel = nil
        let file = URL(fileURLWithPath: repoPath).appendingPathComponent("shared.txt")
        try "base\n".write(to: file, atomically: true, encoding: .utf8)
        _ = try runJj(["describe", "-m", "base"], in: repoPath)
        _ = try runJj(["new", "-m", "conflicting"], in: repoPath)
        try "selected\n".write(to: file, atomically: true, encoding: .utf8)
        _ = try runJj(["new", "-m", "clean", "subject(exact:base)"], in: repoPath)
        _ = try runJj(["new", "-m", "destination", "subject(exact:base)"], in: repoPath)
        try "destination\n".write(to: file, atomically: true, encoding: .utf8)

        viewModel = try RepoViewModel(path: repoPath)
        let viewModel = try XCTUnwrap(viewModel)
        let clean = try viewModel.repo.showSummary(rev: "subject(exact:clean)").info
        let conflicting = try viewModel.repo.showSummary(rev: "subject(exact:conflicting)").info
        let destination = try viewModel.repo.showSummary(rev: "@").info
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))
        let request = DAGRebaseRequest(
            sourceRev: clean.selectionRevision,
            sourceChangeId: clean.changeId.id,
            sourceCommitId: clean.commitId.id,
            sourceLabel: "2 changes",
            destRev: destination.selectionRevision,
            destChangeId: destination.changeId.id,
            destCommitId: destination.commitId.id,
            destLabel: "destination",
            selectionCommitIds: [clean.commitId.id, conflicting.commitId.id]
        )

        viewModel.rebase(request: request)
        try await waitUntil("the rebase finishes") { viewModel.actionNotice != nil }
        let message = viewModel.actionNotice?.message

        XCTAssertFalse(try viewModel.repo.showSummary(rev: clean.changeId.id).info.hasConflict)
        XCTAssertTrue(try viewModel.repo.showSummary(rev: conflicting.changeId.id).info.hasConflict)
        XCTAssertEqual(message, "Rebased 2 changes onto destination. Conflicts need resolution.")
    }

    func testRebaseIsCancelledWhenADraggedChangeWasRewrittenMeanwhile() throws {
        let repoPath = try XCTUnwrap(viewModel?.repoPath)
        viewModel = nil
        _ = try runJj(["describe", "-m", "base"], in: repoPath)
        _ = try runJj(["new", "-m", "first"], in: repoPath)
        _ = try runJj(["new", "-m", "second"], in: repoPath)
        _ = try runJj(["new", "-m", "destination", "subject(exact:base)"], in: repoPath)

        viewModel = try RepoViewModel(path: repoPath)
        let viewModel = try XCTUnwrap(viewModel)
        let before = try viewModel.repo.logGraph(revset: "all()").map(\.change)
        let find = { (subject: String) in
            try XCTUnwrap(before.first { $0.description.trimmingCharacters(in: .whitespacesAndNewlines) == subject })
        }
        let (first, second, destination) = try (find("first"), find("second"), find("destination"))
        let request = DAGRebaseRequest(
            sourceRev: second.selectionRevision,
            sourceChangeId: second.changeId.id,
            sourceCommitId: second.commitId.id,
            sourceLabel: "2 changes",
            destRev: destination.selectionRevision,
            destChangeId: destination.changeId.id,
            destCommitId: destination.commitId.id,
            destLabel: "destination",
            selectionCommitIds: [second.commitId.id, first.commitId.id]
        )
        try viewModel.repo.describe(rev: first.changeId.id, message: "first, reworded")
        try viewModel.setGraph(viewModel.repo.logGraph(revset: "all()"))

        viewModel.rebase(request: request)

        XCTAssertEqual(viewModel.error, "Rebase cancelled: the changes moved while confirming")
        XCTAssertNil(viewModel.actionNotice)
        XCTAssertEqual(try runJj(["log", "--no-graph", "-r", "parents(\(first.changeId.id))", "-T", "description"], in: repoPath), "base")
    }

    func testCombinedComparisonCannotReverse() throws {
        let viewModel = try XCTUnwrap(viewModel)
        viewModel.comparison = Comparison(
            fromId: "roots",
            toId: "heads",
            display: CompareDisplay(
                title: "2 Changes Selected",
                from: "oldest",
                to: "newest",
                isCombinedSelection: true
            )
        )
        viewModel.selectedChangeIds = ["newest", "oldest"]

        XCTAssertFalse(viewModel.canReverseCompare)
        viewModel.reverseCompare()

        XCTAssertEqual(viewModel.comparison?.fromId, "roots")
        XCTAssertEqual(viewModel.comparison?.toId, "heads")
        XCTAssertEqual(viewModel.comparison?.display?.from, "oldest")
        XCTAssertEqual(viewModel.comparison?.display?.to, "newest")
    }

    func testFixAvailabilityFollowsTheJjConfigOnRefresh() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        let repoPath = viewModel.repoPath
        _ = try runJj(["config", "set", "--repo", "fix.tools.fixer.command", #"["cat"]"#], in: repoPath)
        _ = try runJj(["config", "set", "--repo", "fix.tools.fixer.patterns", #"["glob:'**/*"]"#], in: repoPath)
        viewModel.refresh()
        try await waitUntil("a refresh reads the broken tool") { viewModel.fixUnavailableReason != nil }

        _ = try runJj(["config", "set", "--repo", "fix.tools.fixer.patterns", #"["glob:'**/*.txt'"]"#], in: repoPath)
        viewModel.refresh()
        try await waitUntil("a refresh reads the repaired tool") { viewModel.fixUnavailableReason == nil }
    }

    func testFixToolFailuresOutliveTheRefresh() async throws {
        let viewModel = try XCTUnwrap(viewModel)
        let root = URL(fileURLWithPath: viewModel.repoPath)
        let tool = root.appending(path: "fix-tool.sh")
        try "#!/bin/sh\necho 'fixer exploded' >&2\nexit 3\n".write(to: tool, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: tool.path)
        try "b\na\n".write(to: root.appending(path: "unsorted.txt"), atomically: true, encoding: .utf8)
        _ = try runJj(["config", "set", "--repo", "fix.tools.fixer.command", #"["$root/fix-tool.sh"]"#], in: root.path)
        _ = try runJj(["config", "set", "--repo", "fix.tools.fixer.patterns", #"["glob:'**/*.txt'"]"#], in: root.path)

        viewModel.fix(revs: ["@"])

        try await waitUntil("the fix and its refresh finish") {
            viewModel.successActionSignal != 0 && !viewModel.isRefreshingInFlight
        }
        XCTAssertEqual(viewModel.error, "Formatters rewrote 0 of 1 change\nfixer failed on unsorted.txt: fixer exploded")
    }
}
