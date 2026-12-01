import AppKit
@testable import JayJay
import JayJayCore
import SwiftUI
import XCTest

final class MoveToChangePolicyTests: XCTestCase {
    private let source = mockChangeInfo(changeId: "src11111", commitId: "commit-src", description: "source change")
    private let mutableTarget = mockChangeInfo(
        changeId: "dst22222", commitId: "commit-dst", description: "target change\nsecond line", bookmarks: ["feat"]
    )
    private let workingCopyTarget = mockChangeInfo(
        changeId: "wc333333", commitId: "commit-wc", description: "wip", isWorkingCopy: true
    )
    private let immutableTarget = mockChangeInfo(
        changeId: "imm44444", commitId: "commit-imm", description: "mainline", isImmutable: true
    )

    private var entries: [GraphEntry] {
        [workingCopyTarget, source, mutableTarget, immutableTarget].map { GraphEntry(change: $0, edges: []) }
    }

    func testTargetStatesAndDropEligibilityTable() {
        let cases: [(ChangeInfo, MoveToChangeTargetState)] = [
            (mutableTarget, .valid),
            (workingCopyTarget, .valid),
            (source, .ignored),
            (immutableTarget, .refused)
        ]

        for (target, expectedState) in cases {
            XCTAssertEqual(
                MoveToChangeDragPolicy.targetState(for: target, sourceCommitId: source.commitId.id),
                expectedState,
                "Unexpected target state for \(target.commitId.id)"
            )
        }
    }

    func testFilePayloadCarriesSelectionRenameAndRefusesIneligibleSources() throws {
        let single = try XCTUnwrap(MoveFilesPayload.make(
            source: source,
            isCompareMode: false,
            hunks: [testHunk(path: "Sources/App.swift")]
        ))
        XCTAssertEqual(single.paths, ["Sources/App.swift"])
        XCTAssertEqual(single.fileCount, 1)
        XCTAssertEqual(single.singleFileName, "App.swift")
        XCTAssertEqual(MoveToChangePayload.files(single).ghostContent.label, "App.swift")

        let renamed = try XCTUnwrap(MoveFilesPayload.make(
            source: source,
            isCompareMode: false,
            hunks: [testHunk(path: "Sources/New.swift", oldPath: "Sources/Old.swift", hunkType: .renamed)]
        ))
        XCTAssertEqual(renamed.paths, ["Sources/New.swift", "Sources/Old.swift"])
        XCTAssertEqual(renamed.fileCount, 1)
        XCTAssertEqual(renamed.singleFileName, "New.swift")

        let multi = try XCTUnwrap(MoveFilesPayload.make(
            source: workingCopyTarget,
            isCompareMode: false,
            hunks: [testHunk(path: "a.swift"), testHunk(path: "b.swift")]
        ))
        XCTAssertEqual(multi.paths, ["a.swift", "b.swift"])
        XCTAssertEqual(multi.fileCount, 2)
        XCTAssertNil(multi.singleFileName)

        let submodule = testHunk(path: "vendor/sub", newContent: "<git submodule deadbeef>")
        let refusals: [MoveFilesPayload?] = [
            MoveFilesPayload.make(source: source, isCompareMode: true, hunks: [testHunk(path: "a.swift")]),
            MoveFilesPayload.make(source: immutableTarget, isCompareMode: false, hunks: [testHunk(path: "a.swift")]),
            MoveFilesPayload.make(source: source, isCompareMode: false, hunks: []),
            MoveFilesPayload.make(source: source, isCompareMode: false, hunks: [testHunk(path: "a.swift"), submodule])
        ]
        XCTAssertEqual(refusals, [nil, nil, nil, nil])
    }

    func testPickerListsValidDestinationsAndSearchText() {
        let destinations = MoveToChangeDragPolicy.destinations(in: entries, sourceCommitId: source.commitId.id)
        XCTAssertEqual(destinations.map(\.commitId.id), [workingCopyTarget.commitId.id, mutableTarget.commitId.id])
        XCTAssertEqual(
            destinations.map(MoveToChangeDragPolicy.searchText(for:)),
            [
                "wc333333 wip @",
                "dst22222 target change feat"
            ]
        )
    }

    @MainActor
    func testDropCoordinatorProposesOperationAndPerformsValidDropOnly() {
        let coordinator = MoveToChangeCoordinator()
        var shown = entries
        coordinator.entriesProvider = { shown }
        var moved: [(MoveToChangePayload, String)] = []
        coordinator.performMove = { payload, destination in
            moved.append((payload, destination.commitId.id))
        }
        let payload = MoveToChangePayload.files(MoveFilesPayload(
            sourceCommitId: source.commitId.id,
            sourceRev: source.selectionRevision,
            paths: ["a.swift"],
            fileCount: 1,
            singleFileName: "a.swift"
        ))

        coordinator.beginDrag(payload: payload)

        let sourceProposal = coordinator.updateDrop(over: source)
        XCTAssertEqual(sourceProposal.operation, .cancel)
        XCTAssertNil(coordinator.dragState?.hoveredCommitId)

        let immutableProposal = coordinator.updateDrop(over: immutableTarget)
        XCTAssertEqual(immutableProposal.operation, .forbidden)
        XCTAssertEqual(coordinator.dragState?.hoveredCommitId, immutableTarget.commitId.id)
        XCTAssertEqual(coordinator.dragState?.isRefused, true)
        XCTAssertFalse(coordinator.performDrop(on: immutableTarget))
        XCTAssertTrue(moved.isEmpty)

        coordinator.beginDrag(payload: payload)
        let validProposal = coordinator.updateDrop(over: mutableTarget)
        XCTAssertEqual(validProposal.operation, .move)
        XCTAssertEqual(coordinator.dragState?.hoveredCommitId, mutableTarget.commitId.id)
        XCTAssertEqual(coordinator.dragState?.isRefused, false)
        XCTAssertTrue(coordinator.performDrop(on: mutableTarget))
        XCTAssertEqual(moved.count, 1)
        XCTAssertEqual(moved[0].0, payload)
        XCTAssertEqual(moved[0].1, mutableTarget.commitId.id)

        coordinator.beginDrag(payload: payload)
        shown.removeAll { $0.change.commitId.id == source.commitId.id }
        XCTAssertFalse(coordinator.performDrop(on: mutableTarget), "a rewritten source cancels the drop")

        coordinator.beginDrag(payload: payload)
        MoveToChangeCoordinator().beginDrag(payload: payload)
        XCTAssertNil(coordinator.dragState, "a drag from another window replaces a cancelled one")
        XCTAssertEqual(moved.count, 1)
    }

    @MainActor
    func testFileMoveDragModifierDefersPayloadUntilDragStarts() {
        let coordinator = MoveToChangeCoordinator()
        var payloadCalls = 0
        let host = NSHostingView(
            rootView: Text("a.swift")
                .frame(width: 200, height: 28)
                .modifier(FileMoveDragModifier(
                    isEnabled: true,
                    fileName: "a.swift",
                    makePayload: {
                        payloadCalls += 1
                        return nil
                    },
                    coordinator: coordinator
                ))
        )
        host.frame = NSRect(x: 0, y: 0, width: 200, height: 28)
        host.layoutSubtreeIfNeeded()
        XCTAssertEqual(payloadCalls, 0)
    }
}
