@testable import JayJay
import XCTest

final class DetailsCardLayoutTests: XCTestCase {
    private let layout = DetailsCardLayout(scale: 1)
    private let items: [DetailsCardLayout.Item] = [
        .init(role: .item, width: 400),
        .init(role: .item, width: 120),
        .init(role: .summary, width: 60),
        .init(role: .leading, width: 250),
        .init(role: .item, width: 300)
    ]

    func testColumnGivesEachItemALineAndEndsOneWithTheSummary() {
        let frames = layout.frames(items: items, width: 340)

        XCTAssertEqual(frames.map(\.minY), [8, 30, 30, 52, 74])
        XCTAssertEqual(frames[0].width, 312)
        XCTAssertEqual(frames[2].maxX, 326)
    }

    func testRowsPutThePeopleAndDateAboveTheIdentifiers() {
        let frames = layout.frames(items: items, width: 900)

        XCTAssertEqual(frames.map(\.minY), [0, 0, 0, 22, 22])
        XCTAssertEqual(frames.map(\.minX), [0, 418, 556, 0, 268])
    }

    func testRowWrapsWhatDoesNotFitAndCutsAnItemToTheWidth() {
        let frames = layout.frames(items: items, width: 380)

        XCTAssertEqual(frames.map(\.minY), [0, 22, 22, 44, 66])
        XCTAssertEqual(frames[0].width, 380)
    }
}
