import AppKit
@testable import JayJay
import XCTest

@MainActor
final class ScrollPlaceKeeperTests: XCTestCase {
    private final class FlippedView: NSView {
        override var isFlipped: Bool {
            true
        }
    }

    func testAHeldItemKeepsItsPlaceOnceTheDocumentHasRoomForIt() {
        let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 200, height: 100))
        let document = FlippedView(frame: NSRect(x: 0, y: 0, width: 200, height: 1000))
        scroll.documentView = document
        scroll.contentView.scroll(to: NSPoint(x: 0, y: 900))
        let keeper = ScrollPlaceKeeper()

        keeper.hold("file", in: scroll)
        keeper.moved("other", by: 50)
        XCTAssertEqual(scroll.contentView.bounds.minY, 900, "An item that is not held moved the view")

        keeper.moved("file", by: 150)
        XCTAssertEqual(scroll.contentView.bounds.minY, 900, "The view scrolled past the end of a document that had not grown yet")
        document.setFrameSize(NSSize(width: 200, height: 1200))
        XCTAssertEqual(scroll.contentView.bounds.minY, 1050)

        keeper.moved("file", by: -450)
        XCTAssertEqual(scroll.contentView.bounds.minY, 600)
    }
}
