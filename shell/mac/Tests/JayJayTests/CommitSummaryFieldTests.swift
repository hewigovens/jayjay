import AppKit
@testable import JayJay
import Observation
import SwiftUI
import XCTest

@MainActor
final class CommitSummaryFieldTests: XCTestCase {
    func testOnlyAModelChangeReplacesTextBeingComposed() throws {
        let draft = Draft()
        let hosting = NSHostingView(rootView: Host(draft: draft))
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 300, height: 40), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer { window.close() }
        window.contentView = hosting
        hosting.layoutSubtreeIfNeeded()
        let field = try XCTUnwrap(textField(in: hosting))
        XCTAssertTrue(window.makeFirstResponder(field))
        let editor = try XCTUnwrap(field.currentEditor() as? NSTextView)

        editor.setMarkedText("かな", selectedRange: NSRange(location: 2, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        draft.revision += 1
        runUntilMainRunLoopWaits()
        XCTAssertTrue(editor.hasMarkedText(), "a view update with an unchanged summary ended the composition")

        draft.summary = "Generated"
        runUntilMainRunLoopWaits()
        XCTAssertEqual(field.stringValue, "Generated")
        XCTAssertEqual(draft.summary, "Generated", "the replaced composition was written back over the new summary")
    }

    private func textField(in view: NSView) -> NSTextField? {
        (view as? NSTextField) ?? view.subviews.lazy.compactMap { self.textField(in: $0) }.first
    }
}

@MainActor @Observable
private final class Draft {
    var summary = ""
    var revision = 0
}

private struct Host: View {
    @Bindable var draft: Draft

    var body: some View {
        CommitSummaryField(text: $draft.summary, font: .systemFont(ofSize: 13 + CGFloat(draft.revision)))
    }
}
