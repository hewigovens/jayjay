@testable import JayJay
import XCTest

final class DescriptionHeightTests: XCTestCase {
    func testExpandedHeightFollowsThePaneAboveTheFloor() {
        XCTAssertEqual(DescriptionHeight.expanded(paneHeight: 400), 160)
        XCTAssertEqual(DescriptionHeight.expanded(paneHeight: 1000), 400)
    }

    func testPanelShowsMoreThanTheHeaderAndLeavesDiffBelow() {
        XCTAssertEqual(DescriptionHeight.panel(paneHeight: 200), 160)
        XCTAssertEqual(DescriptionHeight.panel(paneHeight: 1000), 600)
    }
}
