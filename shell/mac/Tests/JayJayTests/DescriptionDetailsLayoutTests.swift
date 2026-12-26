@testable import JayJay
import JayJayCore
import SwiftUI
import XCTest

@MainActor
final class DescriptionDetailsLayoutTests: XCTestCase {
    func testTheCardStandsBesideTheTextOrLiesUnderIt() {
        XCTAssertEqual(height(text: 150, layout: .expanded(cardBesideText: true)), 150)
        XCTAssertEqual(height(text: 150, layout: .expanded(cardBesideText: false)), 150 + 12 + 100)
    }

    func testMeasuringPutsLongTextBesideTheCardAndShortTextOverIt() {
        let measure = DescriptionMeasure()
        let pane = DescriptionPane(width: 900, height: 1000, detailsScale: 1, cardHeight: 120, characterWidth: 6, allowsPanel: true)
        func layout(lines: Int) -> DescriptionLayout {
            let description = "Summary\n\n" + String(repeating: "A line of the message.\n", count: lines)
            return measure.layout(of: description, font: .systemFont(ofSize: 12), pane: pane)
        }
        XCTAssertFalse(layout(lines: 2).cardBesideText)
        XCTAssertTrue(layout(lines: 15).cardBesideText)
        XCTAssertNil(layout(lines: 15).panelLimit)
        XCTAssertNotNil(layout(lines: 60).panelLimit)
    }

    private func height(text: CGFloat, layout: DescriptionLayout) -> CGFloat {
        let view = DescriptionDetailsLayout(layout: layout) {
            Color.clear.frame(height: text)
            Color.clear.frame(height: 100)
        }
        return NSHostingController(rootView: view).sizeThatFits(in: CGSize(width: 900, height: 1000)).height
    }
}

extension DescriptionLayout {
    static func expanded(cardBesideText: Bool = false, bodyHeight: Float = 180, panelLimit: Float? = nil) -> DescriptionLayout {
        DescriptionLayout(cardWidth: 340, columnGap: 24, cardBesideText: cardBesideText, bodyHeight: bodyHeight, panelLimit: panelLimit)
    }
}
