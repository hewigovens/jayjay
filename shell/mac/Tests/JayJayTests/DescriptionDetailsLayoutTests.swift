@testable import JayJay
import SwiftUI
import XCTest

@MainActor
final class DescriptionDetailsLayoutTests: XCTestCase {
    func testTheCardStandsBesideTextAtLeastAsTall() {
        XCTAssertEqual(height(text: 100, width: 900), 100)
    }

    func testTheCardLiesUnderShorterText() {
        XCTAssertEqual(height(text: 99, width: 900), 99 + 12 + 100)
    }

    func testTheCardLiesUnderTextInANarrowPane() {
        XCTAssertEqual(height(text: 200, width: 700), 200 + 12 + 100)
    }

    func testTheCardNeedsRoomForItsLargerFont() {
        let small = DescriptionDetailsLayout(typography: Typography(interfaceSize: 12, codeSize: 12))
        let largeCode = DescriptionDetailsLayout(typography: Typography(interfaceSize: 12, codeSize: 20))
        XCTAssertNotNil(small.textWidthBesideCard(in: 900))
        XCTAssertNil(largeCode.textWidthBesideCard(in: 900))
    }

    private func height(text: CGFloat, width: CGFloat) -> CGFloat {
        let layout = DescriptionDetailsLayout(scale: 1, minimumTextWidth: 450) {
            Color.clear.frame(height: text)
            Color.clear.frame(height: 100)
        }
        return NSHostingController(rootView: layout).sizeThatFits(in: CGSize(width: width, height: 1000)).height
    }
}
