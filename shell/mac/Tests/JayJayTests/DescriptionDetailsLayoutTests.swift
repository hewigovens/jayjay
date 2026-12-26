@testable import JayJay
import SwiftUI
import XCTest

@MainActor
final class DescriptionDetailsLayoutTests: XCTestCase {
    func testTheCardStandsBesideTextAtLeastAsTall() {
        XCTAssertEqual(height(text: 100, width: 900), 126, "the actions end below the text")
        XCTAssertEqual(height(text: 200, width: 900), 200)
    }

    func testTheCardLiesUnderShorterText() {
        XCTAssertEqual(height(text: 99, width: 900), 99 + 12 + 126)
    }

    func testTheCardLiesUnderTextInANarrowPane() {
        XCTAssertEqual(height(text: 200, width: 700), 200 + 12 + 126)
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
            Color.clear.frame(height: 100 + DetailsCardLayout(scale: 1).actionsHeight)
        }
        return NSHostingController(rootView: layout).sizeThatFits(in: CGSize(width: width, height: 1000)).height
    }
}
