import AppKit
import JayJayCore
@testable import JayJayDiffUI
import SwiftUI
import XCTest

@MainActor
final class NativeDiffViewContentHeightTests: XCTestCase {
    private static let width: CGFloat = 366
    private static let lineCount = 12

    /// A stacked diff sizes its row from these reports, so a height measured before the text has its width makes the row jump as it scrolls into view.
    func testReportsOnlyTheHeightAtItsLaidOutWidth() throws {
        let longLine = String(repeating: "wrapping words ", count: 12)
        let lines = (0 ..< Self.lineCount).map { index in
            DiffLine(
                oldLineNumber: nil,
                newLineNumber: UInt32(index + 1),
                style: .added,
                spans: [DiffSpan(text: longLine, style: .added, token: .plain)],
                conflictKind: .none,
                noEofNewline: false,
                contextRegion: nil
            )
        }
        let diff = FileDiff(path: "f.swift", language: "swift", lines: lines, whitespaceOnlyHidden: false)
        var reports: [CGFloat] = []

        let hosting = NSHostingView(
            rootView: NativeDiffView(diff: diff, onContentHeightChanged: { reports.append($0) })
        )
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: Self.width, height: 400),
            styleMask: [.titled],
            backing: .buffered,
            defer: false
        )
        window.contentView = hosting
        func settleLayout() {
            hosting.layoutSubtreeIfNeeded()
            RunLoop.main.run(until: Date().addingTimeInterval(0.25))
        }

        settleLayout()
        XCTAssertEqual(reports.count, 1, "reported heights: \(reports)")
        let initial = try XCTUnwrap(reports.last)
        XCTAssertGreaterThan(initial, hosting.bounds.height)

        let replacement = FileDiff(path: "f.swift", language: "swift", lines: lines.reversed(), whitespaceOnlyHidden: false)
        var replacementReports: [CGFloat] = []
        hosting.rootView = NativeDiffView(diff: replacement, onContentHeightChanged: { replacementReports.append($0) })
        settleLayout()
        XCTAssertEqual(replacementReports, [initial])
        XCTAssertEqual(reports, [initial])

        window.setContentSize(NSSize(width: Self.width * 2, height: 400))
        settleLayout()
        XCTAssertLessThan(try XCTUnwrap(replacementReports.last), initial)
    }
}
