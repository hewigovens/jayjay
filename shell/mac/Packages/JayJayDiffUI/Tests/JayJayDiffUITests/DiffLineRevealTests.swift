import AppKit
import JayJayCore
@testable import JayJayDiffUI
import SwiftUI
import XCTest

@MainActor
final class DiffLineRevealTests: XCTestCase {
    func testRevealSelectsTheNameOnItsLine() throws {
        let lines = (UInt32(1) ... 60).map { number in
            line(number, number == 50
                ? [
                    DiffSpan(text: "/* Cache */ ", style: .added, token: .comment),
                    DiffSpan(text: "struct CacheKey: Cache {}", style: .added, token: .plain)
                ]
                : [DiffSpan(text: "Cache", style: .added, token: .plain)])
        }
        for sideBySide in [false, true] {
            let selected = try reveal(.new(50), name: "Cache", in: lines, sideBySide: sideBySide)
            let text = selected.textView.string as NSString
            let line = text.range(of: "struct CacheKey: Cache")
            XCTAssertEqual(selected.textView.selectedRange(), NSRange(location: NSMaxRange(line) - 5, length: 5))
            XCTAssertTrue(try selected.textView.visibleRect.intersects(XCTUnwrap(selected.lineRect(at: line.location))), "side by side: \(sideBySide)")
        }
    }

    func testRevealSelectsTheNameOnARemovedLine() throws {
        let removed = DiffLine(
            oldLineNo: 1,
            newLineNo: nil,
            style: .removed,
            spans: [DiffSpan(text: "load(old)", style: .removed, token: .plain)],
            conflictKind: .none,
            noEofNewline: false,
            contextRegion: nil
        )
        for sideBySide in [false, true] {
            let added = line(1, [DiffSpan(text: "load(new)", style: .added, token: .plain)])
            let selected = try reveal(.old(1), name: "load", in: [removed, added], sideBySide: sideBySide)
            let start = selected.textView.selectedRange().location
            XCTAssertTrue((selected.textView.string as NSString).substring(from: start).hasPrefix("load(old)"), "side by side: \(sideBySide)")
            XCTAssertEqual(selected.symbolHit(at: start)?.line, .old(1))
        }
    }

    func testNamesAreWholeAcrossWrappedRows() throws {
        let lines = (UInt32(1) ... 60).map { number in
            let text = String(repeating: "x", count: Int(number)) + " Store::calculateTotal()"
            return line(number, [DiffSpan(text: text, style: .added, token: .plain)])
        }
        let container = try reveal(.new(1), name: "calculateTotal", in: lines, sideBySide: true)
        var wrapped: [UInt32] = []
        for number in lines.compactMap(\.newLineNo) {
            let rows = container.viewportLineLocations.filter { $0.sourceLine == .new(number) }
            let last = try XCTUnwrap(rows.last { !$0.spans.isEmpty })
            // The row ends with "()" and a line break; line 1 stays unwrapped.
            let end = NSMaxRange(last.characterRange) - 4
            guard end >= last.characterRange.location else { continue }
            let hit = try XCTUnwrap(container.symbolHit(at: end), "line \(number)")
            XCTAssertEqual(hit.symbol.name, "Store::calculateTotal", "line \(number)")
            let shown = (container.textView.string as NSString).substring(with: hit.characterRange)
            XCTAssertEqual(shown.replacingOccurrences(of: "\n", with: ""), "calculateTotal", "line \(number)")
            let qualified = (container.textView.string as NSString).range(of: "Store", options: .backwards, range: NSRange(location: 0, length: hit.characterRange.location))
            if qualified.length > 0, rows.contains(where: { NSLocationInRange(qualified.location, $0.characterRange) }) {
                container.textView.setSelectedRange(NSUnionRange(qualified, hit.characterRange))
                XCTAssertEqual(container.selectedSymbol?.name, "Store::calculateTotal", "line \(number)")
            }
            if shown.contains("\n") {
                wrapped.append(number)
            }
        }
        let number = try XCTUnwrap(wrapped.first, "No name wrapped")
        let selected = try reveal(.new(number), name: "calculateTotal", in: lines, sideBySide: true)
        let shown = (selected.textView.string as NSString).substring(with: selected.textView.selectedRange())
        XCTAssertEqual(shown.replacingOccurrences(of: "\n", with: ""), "calculateTotal")
    }

    private func line(_ number: UInt32, _ spans: [DiffSpan]) -> DiffLine {
        DiffLine(oldLineNo: nil, newLineNo: number, style: .added, spans: spans, conflictKind: .none, noEofNewline: false, contextRegion: nil)
    }

    /// The one diff that ends up with a selection.
    private func reveal(_ line: DiffSourceLine, name: String, in lines: [DiffLine], sideBySide: Bool) throws -> DiffTextContainerView {
        _ = NSApplication.shared
        let diff = FileDiff(path: "a.rs", language: "rust", lines: lines, whitespaceOnlyHidden: false)
        let revealed = expectation(description: "revealed")
        let reveal = DiffLineReveal(id: UUID(), line: line, name: name) { revealed.fulfill() }
        let hosting = NSHostingView(rootView: Group {
            if sideBySide {
                SideBySideDiffView(diff: diff, onFindSymbol: { _ in }, lineReveal: reveal)
            } else {
                NativeDiffView(diff: diff, onFindSymbol: { _ in }, lineReveal: reveal)
            }
        }.frame(width: 700, height: 200))
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 700, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        addTeardownBlock { @MainActor in window.close() }
        window.contentView = hosting
        hosting.layoutSubtreeIfNeeded()
        wait(for: [revealed], timeout: 2)

        func containers(in view: NSView) -> [DiffTextContainerView] {
            (view as? DiffTextContainerView).map { [$0] } ?? view.subviews.flatMap { containers(in: $0) }
        }
        let selected = containers(in: hosting).filter { $0.textView.selectedRange().length > 0 }
        XCTAssertEqual(selected.count, 1, "side by side: \(sideBySide)")
        return try XCTUnwrap(selected.first)
    }
}
