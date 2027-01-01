import AppKit
@testable import JayJay
import JayJayCore
@testable import JayJayDiffUI
import SwiftUI
import XCTest

@MainActor
final class DiffSectionInteractionTests: XCTestCase {
    func testReturningUnifiedCardUsesWrappedHeightBeforeLayoutCallback() throws {
        try checkReturningCard(banner: false)
        try checkReturningCard(banner: true)
    }

    private func checkReturningCard(banner: Bool) throws {
        let suite = "DiffSectionInteractionTests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let settings = AppSettings(defaults: defaults)
        let heights = StackedDiffHeights()
        let text = String(repeating: "long line of text ", count: 20)
        let hunk = testHunk(path: "wrapped.txt", newContent: text)
        let line = DiffLine(
            oldLineNumber: nil, newLineNumber: 1, style: .added,
            spans: [DiffSpan(text: text, style: .unchanged, token: .plain)],
            conflictKind: .none, noEofNewline: false, contextRegion: nil
        )
        let loaded = DiffSectionLoadedDiff(
            path: hunk.path,
            fileDiff: FileDiff(path: hunk.path, language: "plaintext", lines: [line], whitespaceOnlyHidden: banner),
            displayLines: [line],
            content: DiffLoadedContent(oldContent: nil, newContent: text),
            basis: DiffStore.key(.init(
                hunk: hunk, rev: nil, commitId: "c1", compareFromRev: nil,
                ignoreWhitespace: false, syntaxAware: settings.syntaxAwareDiff, projectionMode: nil
            ))
        )
        func card() -> NSView {
            let section = DiffSection(
                hunk: hunk, rev: nil, commitId: "c1", repo: nil, actions: nil, isWorkingCopy: false,
                diffStore: DiffStore(), reviewStore: nil, noteEditor: .constant(nil),
                fitsContent: true, stackedHeights: heights, loadedDiff: loaded
            )
            return NSHostingView(rootView: section.environment(settings).frame(width: 360).fixedSize())
        }
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 360, height: 400), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer { window.close() }
        let first = card()
        window.contentView = first
        first.layoutSubtreeIfNeeded()
        let estimate = first.fittingSize.height
        RunLoop.main.run(until: Date().addingTimeInterval(0.25))
        let wrapped = first.fittingSize.height
        XCTAssertGreaterThan(wrapped, estimate)
        let returning = card()
        window.contentView = returning
        returning.layoutSubtreeIfNeeded()
        XCTAssertEqual(returning.fittingSize.height, wrapped)
        RunLoop.main.run(until: Date().addingTimeInterval(0.25))
        XCTAssertEqual(returning.fittingSize.height, wrapped)
    }

    func testImageDividerDragIsNotIntercepted() throws {
        let content = DiffContent(content: nil, preview: .image(path: "/unavailable-preview.png"))
        let hunk = DiffHunk(
            path: "preview.png",
            oldPath: nil,
            old: content,
            new: content,
            hunkType: .modified,
            supportsConflictEditor: false,
            supportsFileEditor: false,
            reviewIdentity: "image",
            projection: nil
        )
        let section = DiffSection(
            hunk: hunk,
            rev: nil,
            repo: nil,
            actions: nil,
            isWorkingCopy: false,
            diffStore: DiffStore(),
            reviewStore: nil,
            noteEditor: .constant(nil)
        )
        let settings = try AppSettings(defaults: XCTUnwrap(UserDefaults(suiteName: "DiffSectionInteractionTests")))
        let hosting = NSHostingView(rootView: section.environment(settings))
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 420, height: 400), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer { window.close() }
        window.contentView = hosting
        window.orderBack(nil)
        hosting.layoutSubtreeIfNeeded()
        for _ in 0 ..< 5 {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        let divider = try XCTUnwrap(findDivider(in: hosting))
        let start = divider.convert(NSPoint(x: divider.bounds.midX, y: divider.bounds.midY), to: nil)
        for (type, dx) in [(NSEvent.EventType.leftMouseDown, 0.0), (.leftMouseDragged, 40.0), (.leftMouseUp, 40.0)] {
            try window.sendEvent(XCTUnwrap(NSEvent.mouseEvent(
                with: type, location: NSPoint(x: start.x + dx, y: start.y), modifierFlags: [],
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, eventNumber: 0, clickCount: 1, pressure: 0
            )))
        }
        for _ in 0 ..< 5 {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        let finish = divider.convert(NSPoint(x: divider.bounds.midX, y: divider.bounds.midY), to: nil)
        XCTAssertEqual(finish.x, start.x + 40, accuracy: 1)
    }

    private func findDivider(in view: NSView) -> ImageDiffDivider.MouseView? {
        if let divider = view as? ImageDiffDivider.MouseView {
            return divider
        }
        return view.subviews.lazy.compactMap { self.findDivider(in: $0) }.first
    }
}
