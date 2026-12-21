@testable import JayJay
import JayJayCore
import SwiftUI
import XCTest

@MainActor
final class DAGViewModelTests: XCTestCase {
    func testReturnsSelectedRevisionsInVisibleOrder() {
        let first = makeEntry(changeId: "first", commitId: "first-commit")
        let middle = makeEntry(changeId: "middle", commitId: "middle-commit")
        let last = makeEntry(changeId: "last", commitId: "last-commit")
        let viewModel = makeViewModel(
            entries: [first, middle, last],
            selectedId: "last",
            selectedIds: ["last", "first"]
        )

        XCTAssertEqual(viewModel.selectedRevisions, ["first", "last"])
        XCTAssertTrue(viewModel.isSelected(first.change))
        XCTAssertFalse(viewModel.isSelected(middle.change))
    }

    func testSelectionCapabilitiesAnswerByRow() {
        let base = makeEntry(changeId: "base", commitId: "base-commit")
        let left = makeEntry(
            changeId: "left", commitId: "left-commit", parents: ["base-commit"], version: .unique
        )
        let right = makeEntry(
            changeId: "right", commitId: "right-commit", parents: ["base-commit"], version: .unique
        )
        let child = makeEntry(
            changeId: "child", commitId: "child-commit", parents: ["left-commit"], version: .unique
        )
        let heads = makeViewModel(
            entries: [child, left, right, base],
            selectedId: "right",
            selectedIds: ["left", "right"]
        )

        XCTAssertTrue(heads.canRebaseSelection(onto: base.change))
        XCTAssertFalse(heads.canRebaseSelection(onto: child.change))
    }

    func testDivergentSelectionIsIdentifiedByCommitId() {
        let first = makeEntry(changeId: "shared", commitId: "first", version: .divergent)
        let second = makeEntry(changeId: "shared", commitId: "second", version: .divergent)
        let viewModel = makeViewModel(entries: [first, second], selectedId: "first")

        XCTAssertEqual(viewModel.selectedRevisions, ["first"])
        XCTAssertEqual(viewModel.change(for: "shared")?.commitId.id, "first")
    }

    func testChangeIdNamesTheVisibleVersionWhenAHiddenOneIsListedFirst() {
        let hidden = makeEntry(changeId: "shared", commitId: "remote", version: .hidden)
        let visible = GraphEntry(change: mockChangeInfo(changeId: "shared", commitId: "local"), edges: [])
        let viewModel = makeViewModel(entries: [hidden, visible], selectedId: "shared")

        XCTAssertEqual(viewModel.change(for: "shared")?.commitId.id, "local")
        XCTAssertEqual(viewModel.selectedRevision(for: "remote"), "remote")
        XCTAssertTrue(viewModel.isSelected(visible.change))
        XCTAssertFalse(viewModel.isSelected(hidden.change))
    }

    func testCancelsMissingHoverTarget() {
        let entry = makeEntry(changeId: "present", commitId: "present-commit")
        let viewModel = makeViewModel(entries: [entry], selectedId: nil)

        XCTAssertTrue(viewModel.shouldCancelRebaseDrag(for: "missing-commit"))
        XCTAssertFalse(viewModel.shouldCancelRebaseDrag(for: "present-commit"))
        XCTAssertFalse(viewModel.shouldCancelRebaseDrag(for: nil))
    }

    func testDivergentSiblingsReturnsOtherCommitsWithSameChangeId() {
        let a = makeEntry(changeId: "same", commitId: "commit-a", version: .divergent)
        let b = makeEntry(changeId: "same", commitId: "commit-b", version: .divergent)
        let other = makeEntry(changeId: "other", commitId: "commit-c")
        let hidden = makeEntry(changeId: "same", commitId: "remote", version: .hidden)
        let viewModel = makeViewModel(entries: [a, b, hidden, other], selectedId: nil)

        XCTAssertEqual(viewModel.divergentSiblings(of: a.change).map(\.commitId.id), ["commit-b"])
    }

    func testDivergentSiblingsEmptyForNonDivergentChange() {
        let solo = makeEntry(changeId: "solo", commitId: "commit-a")
        let viewModel = makeViewModel(entries: [solo], selectedId: nil)

        XCTAssertTrue(viewModel.divergentSiblings(of: solo.change).isEmpty)
    }

    func testDivergentSiblingLabelUsesShortCommitAndFirstLine() {
        let change = makeEntry(changeId: "x", commitId: "abcdef1234567890", version: .divergent).change
        XCTAssertEqual(DAGView.divergentSiblingLabel(change), "abcdef12 — entry")
    }

    func testMovesSelectionForwardAndBack() {
        let first = makeEntry(changeId: "first", commitId: "first-commit")
        let second = makeEntry(changeId: "second", commitId: "second-commit")
        let viewModel = makeViewModel(entries: [first, second], selectedId: "first")

        XCTAssertEqual(viewModel.selectedChangeId(afterMovingBy: 1), "second")
        XCTAssertNil(viewModel.selectedChangeId(afterMovingBy: -1))
    }

    func testMovesSelectionAcrossDivergentRowsByCommitId() {
        let first = makeEntry(changeId: "same", commitId: "first-commit", version: .divergent)
        let second = makeEntry(changeId: "same", commitId: "second-commit", version: .divergent)
        let viewModel = makeViewModel(entries: [first, second], selectedId: "first-commit")

        XCTAssertEqual(viewModel.selectedChangeId(afterMovingBy: 1), "second-commit")
    }

    func testMovesSelectionAlongTheSelectedLane() {
        let entries = [
            makeEntry(changeId: "mine", commitId: "mine-commit", parents: ["trunk-commit"]),
            makeEntry(changeId: "other", commitId: "other-commit", parents: ["trunk-commit"]),
            makeEntry(changeId: "trunk", commitId: "trunk-commit")
        ]
        var viewModel = makeViewModel(entries: entries, selectedId: "mine")
        viewModel.selectionGraph = DagSelectionGraph(entries: entries)

        XCTAssertEqual(viewModel.selectedChangeId(afterMovingBy: 1), "trunk")
        XCTAssertNil(viewModel.selectedChangeId(afterMovingBy: -1))
        XCTAssertEqual(viewModel.selectedChangeId(acrossLanesRightward: true), "other")
        var other = makeViewModel(entries: entries, selectedId: "other")
        other.selectionGraph = viewModel.selectionGraph
        XCTAssertNil(other.selectedChangeId(afterMovingBy: 1))
        XCTAssertNil(viewModel.selectedChangeId(acrossLanesRightward: false))
        XCTAssertEqual(viewModel.activeLane.map { [$0.lane, $0.firstRow, $0.lastRow] }, [0, 0, 2])

        var unfocused = makeViewModel(entries: entries, selectedId: "mine")
        unfocused.selectionGraph = viewModel.selectionGraph
        unfocused.isActivePane = false
        XCTAssertEqual(unfocused.activeLane.map { [$0.lane, $0.firstRow, $0.lastRow] }, [0, 0, 2])

        var multiple = makeViewModel(entries: entries, selectedId: "mine", selectedIds: ["mine", "trunk"])
        multiple.selectionGraph = viewModel.selectionGraph
        XCTAssertNil(multiple.selectedChangeId(acrossLanesRightward: true))
    }

    func testUsesListEndsWithoutSelection() {
        let first = makeEntry(changeId: "first", commitId: "first-commit")
        let second = makeEntry(changeId: "second", commitId: "second-commit")
        let viewModel = makeViewModel(entries: [first, second], selectedId: nil)

        XCTAssertEqual(viewModel.selectedChangeId(afterMovingBy: 1), "first")
        XCTAssertEqual(viewModel.selectedChangeId(afterMovingBy: -1), "second")
    }

    func testUsesCommitIdForDivergentSelection() {
        let entry = makeEntry(changeId: "change", commitId: "commit", version: .divergent)
        let viewModel = makeViewModel(entries: [entry], selectedId: nil)

        XCTAssertEqual(viewModel.selectedRevision(for: "change"), "commit")
    }

    func testScrollIdUsesCommitIdForDivergentChange() {
        let entry = makeEntry(changeId: "change", commitId: "commit", version: .divergent)
        let viewModel = makeViewModel(entries: [entry], selectedId: nil)

        XCTAssertEqual(viewModel.scrollId(for: "change"), "commit")
    }

    func testBookmarkDiffRequestResolvesTheSelectedChange() {
        let base = makeEntry(changeId: "base", commitId: "base-commit", bookmarks: ["main"])
        let head = makeEntry(changeId: "head", commitId: "head-commit", bookmarks: ["feature"])
        let viewModel = makeViewModel(entries: [base, head], selectedId: "base")

        let request = viewModel.bookmarkDiffRequest(from: "base", to: head.change)

        XCTAssertEqual(request?.base.rev, "\"main\"")
        XCTAssertEqual(request?.head.rev, "\"feature\"")
        XCTAssertNil(viewModel.bookmarkDiffRequest(from: "not-in-graph", to: head.change))
    }

    func testUsesJKNavigation() {
        XCTAssertEqual(
            DAGViewModel.selectionDelta(keyCode: 0, charactersIgnoringModifiers: "j", controlPressed: false),
            1
        )
        XCTAssertEqual(
            DAGViewModel.selectionDelta(keyCode: 0, charactersIgnoringModifiers: "k", controlPressed: false),
            -1
        )
    }

    func testUsesCtrlNPNavigation() {
        XCTAssertEqual(
            DAGViewModel.selectionDelta(keyCode: 0, charactersIgnoringModifiers: "n", controlPressed: true),
            1
        )
        XCTAssertEqual(
            DAGViewModel.selectionDelta(keyCode: 0, charactersIgnoringModifiers: "p", controlPressed: true),
            -1
        )
    }

    func testIgnoresPlainNPNavigation() {
        XCTAssertNil(DAGViewModel.selectionDelta(keyCode: 0, charactersIgnoringModifiers: "n", controlPressed: false))
        XCTAssertNil(DAGViewModel.selectionDelta(keyCode: 0, charactersIgnoringModifiers: "p", controlPressed: false))
    }

    private func makeViewModel(
        entries: [GraphEntry],
        selectedId: String?,
        selectedIds: [String] = []
    ) -> DAGViewModel {
        DAGViewModel(
            entries: entries,
            selectedId: selectedId,
            selectedIds: selectedIds,
            compareFromId: nil,
            rebaseDrag: nil,
            bookmarkDrag: nil,
            colorScheme: .light,
            layout: DAGLayout(entries: entries),
            capabilities: capabilities(entries: entries, selectedId: selectedId, selectedIds: selectedIds)
        )
    }

    private func capabilities(
        entries: [GraphEntry],
        selectedId: String?,
        selectedIds: [String]
    ) -> DAGSelectionCapabilities {
        let revisions = Set(selectedIds.isEmpty ? [selectedId].compactMap { $0 } : selectedIds)
        return DAGSelectionCapabilities(
            graph: DagSelectionGraph(entries: entries),
            entries: entries,
            selectedCommitIds: entries.map(\.change)
                .filter { revisions.contains($0.selectionRevision) }
                .map(\.commitId.id)
        )
    }

    private func makeEntry(
        changeId: String,
        commitId: String,
        parents: [String] = [],
        bookmarks: [String] = [],
        tags: [String] = [],
        isImmutable: Bool = false,
        version: ChangeVersion = .unique
    ) -> GraphEntry {
        GraphEntry(
            change: mockChangeInfo(
                changeId: changeId,
                commitId: commitId,
                description: "entry",
                parents: parents,
                bookmarks: bookmarks,
                tags: tags,
                isImmutable: isImmutable,
                version: version
            ),
            edges: parents.map { GraphEdge(target: $0, edgeType: .direct) }
        )
    }
}
