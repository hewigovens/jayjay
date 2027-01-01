import AppKit
@testable import JayJay
import XCTest

@MainActor
final class FilterFocusReleaseTests: XCTestCase {
    func testOnlyTheFilterInItsOwnWindowLosesTyping() throws {
        let (typing, other) = (window(), window())
        defer {
            typing.close()
            other.close()
        }
        let filter = NSTextField(frame: NSRect(x: 0, y: 0, width: 100, height: 22))
        filter.setAccessibilityIdentifier(AID.FileList.filterField)
        try XCTUnwrap(typing.contentView).addSubview(filter)
        typing.makeFirstResponder(filter)
        XCTAssertTrue(typing.isEditingFilterOrFind)

        try XCTUnwrap(other.contentView).addSubview(FilterFocusRelease.ReleaseView())
        XCTAssertTrue(typing.isEditingFilterOrFind)

        try XCTUnwrap(typing.contentView).addSubview(FilterFocusRelease.ReleaseView())
        XCTAssertFalse(typing.isEditingFilterOrFind)
    }

    private func window() -> NSWindow {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 200, height: 100), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        return window
    }
}
