import AppKit
import JayJayCore
@testable import JayJayDiffUI
import SwiftUI
import XCTest

@MainActor
final class NativeDiffViewSelectionRefreshTests: XCTestCase {
    func testSelectionChangeRefreshesOnlyTheGutter() {
        let diff = FileDiff(
            path: "file.swift",
            language: "swift",
            lines: [addedLine(1), addedLine(2)],
            whitespaceOnlyHidden: false
        )
        let initialActions = SelectionActions(selected: [1, 2])
        let hosting = NSHostingView(rootView: view(diff: diff, actions: initialActions))
        let window = host(hosting)
        waitForRender(hosting)
        guard let container = findContainer(in: hosting) else {
            return XCTFail("DiffTextContainerView not found in hierarchy")
        }
        let contentEdited = expectation(description: "Selection refresh edited diff content")
        contentEdited.isInverted = true
        let observer = NotificationCenter.default.addObserver(
            forName: NSTextStorage.didProcessEditingNotification,
            object: container.textView.textStorage,
            queue: .main
        ) { _ in
            contentEdited.fulfill()
        }
        defer { NotificationCenter.default.removeObserver(observer) }
        XCTAssertEqual(glyphCount("✓", in: container.gutterTextView.string), 2)

        let updatedActions = SelectionActions(selected: [2])
        hosting.rootView = view(diff: diff, actions: updatedActions)
        waitForRender(hosting)

        wait(for: [contentEdited], timeout: 0.05)
        XCTAssertEqual(glyphCount("✓", in: container.gutterTextView.string), 1)
        XCTAssertEqual(glyphCount("□", in: container.gutterTextView.string), 1)
        container.gutterTextView.toggleLineCheckbox?(1)
        XCTAssertEqual(updatedActions.toggledLines, [1])
        XCTAssertTrue(initialActions.toggledLines.isEmpty)
        _ = window
    }

    func testStackedRefreshReusesTextAndRebindsReviewActions() throws {
        func card(_ actions: ReviewActions, emphasis: DiffSpanStyle = .added) -> some View {
            NativeDiffView(
                diff: FileDiff(path: "a.swift", language: "swift", lines: [addedLine(1, emphasis: emphasis)], whitespaceOnlyHidden: false),
                gutterActions: actions,
                onContentHeightChanged: { _ in }
            ).frame(width: 366, height: 160)
        }

        let initial = ReviewActions()
        let hosting = NSHostingView(rootView: card(initial))
        let window = host(hosting)
        defer { window.orderOut(nil) }
        waitForRender(hosting)
        let container = try XCTUnwrap(findContainer(in: hosting))
        let gutter = container.gutterTextView
        let manager = try XCTUnwrap(gutter.layoutManager as? DiffLayoutManager)
        let edited = expectation(description: "Unchanged card edited its text storage")
        edited.isInverted = true
        let observers = [gutter, container.textView].map { view in
            NotificationCenter.default.addObserver(
                forName: NSTextStorage.didProcessEditingNotification, object: view.textStorage, queue: .main
            ) { _ in edited.fulfill() }
        }
        let updated = ReviewActions()
        hosting.rootView = card(updated)
        waitForRender(hosting)
        wait(for: [edited], timeout: 0.05)
        observers.forEach(NotificationCenter.default.removeObserver)
        let index = try XCTUnwrap(gutter.groupIndexAtLineNumber[1])
        gutter.toggleReviewCheckbox?(index)
        XCTAssertTrue(updated.toggled)
        XCTAssertFalse(initial.toggled)

        hosting.rootView = card(ReviewActions(state: .reviewed))
        waitForRender(hosting)
        XCTAssertEqual(manager.lineStripeColors.first, .controlAccentColor)
        let storage = try XCTUnwrap(container.textView.textStorage)
        XCTAssertNotNil(storage.attribute(.diffWordHighlightColor, at: 0, effectiveRange: nil))
        hosting.rootView = card(ReviewActions(state: .reviewed), emphasis: .unchanged)
        waitForRender(hosting)
        XCTAssertNil(storage.attribute(.diffWordHighlightColor, at: 0, effectiveRange: nil))
    }

    func testReturningCardRebindsActionsAndDoesNotRecycleSelection() async throws {
        let cache = StackedDiffViewCache()
        let diff = FileDiff(path: "a.swift", language: "swift", lines: [addedLine(1)], whitespaceOnlyHidden: false)
        func card(_ actions: ReviewActions) -> AnyView {
            AnyView(NativeDiffView(
                diff: diff, stackedCache: cache, gutterActions: actions,
                displayLines: diff.lines, onContentHeightChanged: { _ in }
            ))
        }
        let first = ReviewActions()
        let original = try autoreleasepool {
            let hosting = NSHostingView(rootView: card(first))
            let window = host(hosting)
            waitForRender(hosting)
            let view = try XCTUnwrap(findContainer(in: hosting))
            hosting.rootView = AnyView(EmptyView())
            waitForRender(hosting)
            window.contentView = nil
            window.orderOut(nil)
            return view
        }
        for _ in 0 ..< 20 where original.superview != nil {
            try await Task.sleep(for: .milliseconds(20))
        }
        XCTAssertNil(original.gutterTextView.toggleReviewCheckbox)

        let next = ReviewActions()
        let hosting = NSHostingView(rootView: card(next))
        let window = host(hosting)
        defer { window.orderOut(nil) }
        waitForRender(hosting)
        let returned = try XCTUnwrap(findContainer(in: hosting))
        XCTAssertTrue(returned === original)
        let gutter = returned.gutterTextView
        try gutter.toggleReviewCheckbox?(XCTUnwrap(gutter.groupIndexAtLineNumber[1]))
        XCTAssertTrue(next.toggled)
        XCTAssertFalse(first.toggled)

        returned.textView.setSelectedRange(NSRange(location: 0, length: 2))
        hosting.rootView = AnyView(EmptyView())
        waitForRender(hosting)
        hosting.rootView = card(next)
        waitForRender(hosting)
        let unselected = try XCTUnwrap(findContainer(in: hosting))
        XCTAssertEqual(unselected.textView.selectedRange().length, 0)
    }

    private func view(diff: FileDiff, actions: SelectionActions) -> some View {
        NativeDiffView(diff: diff, gutterActions: actions, contentGeneration: 1)
            .frame(width: 366, height: 160)
    }

    private func addedLine(_ number: Int, emphasis: DiffSpanStyle = .added) -> DiffLine {
        DiffLine(
            oldLineNumber: nil,
            newLineNumber: UInt32(number),
            style: .added,
            spans: [DiffSpan(text: "line \(number)", style: emphasis, token: .plain)],
            conflictKind: .none,
            noEofNewline: false,
            contextRegion: nil
        )
    }

    private func glyphCount(_ glyph: Character, in text: String) -> Int {
        text.reduce(into: 0) { count, character in
            if character == glyph {
                count += 1
            }
        }
    }

    private func host(_ hosting: NSView) -> NSWindow {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 366, height: 160),
            styleMask: [.titled],
            backing: .buffered,
            defer: false
        )
        window.contentView = hosting
        return window
    }

    private func waitForRender(_ hosting: NSView) {
        hosting.layoutSubtreeIfNeeded()
        for _ in 0 ..< 5 {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
    }

    private func findContainer(in view: NSView) -> DiffTextContainerView? {
        if let container = view as? DiffTextContainerView {
            return container
        }
        for subview in view.subviews {
            if let container = findContainer(in: subview) {
                return container
            }
        }
        return nil
    }
}

private final class SelectionActions: DiffGutterSelectionActions {
    let selected: Set<Int>
    private(set) var toggledLines: [Int] = []

    init(selected: Set<Int>) {
        self.selected = selected
    }

    var currentSelectedLineRange: ClosedRange<Int>? {
        nil
    }

    func didSelectLines(_ lineRange: ClosedRange<Int>) {}

    func selectFile() {}

    func toggleChangeGroup(_ lineRange: ClosedRange<Int>) {}

    func lineCheckboxState(for lineNumber: Int) -> DiffGutterCheckboxState? {
        selected.contains(lineNumber) ? .selected : .unselected
    }

    func toggleLineCheckbox(_ lineNumber: Int) {
        toggledLines.append(lineNumber)
    }
}

private final class ReviewActions: DiffGutterReviewActions {
    let state: DiffGutterHunkReviewState
    var currentSelectedLineRange: ClosedRange<Int>?
    let reviewModeEnabled = true
    var toggled = false

    init(state: DiffGutterHunkReviewState = .unreviewed) {
        self.state = state
    }

    func didSelectLines(_ lineRange: ClosedRange<Int>) {}
    func hunkReviewState(groupIndex _: UInt32) -> DiffGutterHunkReviewState { state }
    func toggleHunkReviewed(groupIndex _: UInt32) { toggled = true }
}
