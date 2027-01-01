@testable import JayJay
import XCTest

final class DetailsCardLayoutTests: XCTestCase {
    private let items: [DetailsCardLayout.Item] = [
        .init(role: .item, width: 400),
        .init(role: .item, width: 120),
        .init(role: .summary, width: 60),
        .init(role: .leading, width: 250),
        .init(role: .item, width: 300),
        .init(role: .actions, width: 200)
    ]

    func testACardGivesEachItemALineAndKeepsTheActionsAtTheBottom() {
        let layout = DetailsCardLayout(scale: 1, isCard: true)
        let frames = layout.frames(items: items, width: 340)

        XCTAssertEqual(frames.map(\.minY), [8, 30, 30, 52, 74, 108])
        XCTAssertEqual(frames[0].width, 312)
        XCTAssertEqual(frames[2].maxX, 326)
        XCTAssertEqual(frames[5].maxX, 340)
        XCTAssertEqual(layout.height(cardLines: 4), frames[4].maxY + 8)

        XCTAssertEqual(layout.frames(items: items, width: 340, height: 300)[5].maxY, 300)
    }

    func testColumnsLineUpAndTheActionsEndTheLastLine() {
        let frames = DetailsCardLayout(scale: 1, isCard: false).frames(items: items, width: 1000)

        XCTAssertEqual(frames.map(\.minY), [0, 0, 0, 22, 22, 22])
        XCTAssertEqual(frames.map(\.minX), [0, 424, 556, 0, 424, 800])
    }

    func testANarrowPaneGivesTheActionsTheirOwnLine() {
        let layout = DetailsCardLayout(scale: 1, isCard: false)

        XCTAssertEqual(layout.frames(items: items, width: 800).map(\.minY), [0, 0, 0, 22, 22, 44])
        let shortened = layout.frames(items: [.init(role: .person, width: 400)] + items.dropFirst(), width: 600)
        XCTAssertEqual(shortened.map(\.minX), [0, 274, 406, 0, 274, 400])
        XCTAssertEqual(shortened[0].width, 250)
        let single = layout.frames(items: items, width: 380)
        XCTAssertEqual(single.map(\.minY), [0, 22, 22, 44, 66, 88])
        XCTAssertEqual(single[0].width, 380)
    }
}
