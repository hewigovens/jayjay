import AppKit
@testable import JayJay
import SwiftUI
import XCTest

@MainActor
final class StableWidthScrollViewTests: XCTestCase {
    func testContentFollowsPaneWidthRegardlessOfLegacyScrollerVisibility() throws {
        let fitting = try widths(contentHeight: 100)
        let overflowing = try widths(contentHeight: 1000)
        XCTAssertEqual(fitting, overflowing)
    }

    private func widths(contentHeight: CGFloat) throws -> [CGFloat] {
        let size = NSSize(width: 400, height: 400)
        let probe = WidthProbe()
        let root = StableWidthScrollView(scrollerStyle: .legacy) {
            Color.clear
                .frame(maxWidth: .infinity)
                .frame(height: contentHeight)
                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { probe.width = $0 }
        }
        let hosting = NSHostingView(rootView: root)
        let window = NSWindow(contentRect: NSRect(origin: .zero, size: size), styleMask: [.titled], backing: .buffered, defer: false)
        window.contentView = hosting
        hosting.layoutSubtreeIfNeeded()
        let scrollView = try XCTUnwrap(scrollView(in: hosting))
        scrollView.scrollerStyle = .legacy
        return try [size.width, 300, 500].map { width in
            window.setContentSize(NSSize(width: width, height: size.height))
            for _ in 0 ..< 5 {
                RunLoop.main.run(until: Date().addingTimeInterval(0.05))
                hosting.layoutSubtreeIfNeeded()
            }
            let measured = try XCTUnwrap(probe.width)
            let scroller = try XCTUnwrap(scrollView.verticalScroller)
            XCTAssertEqual(scrollView.scrollerStyle, .legacy)
            XCTAssertEqual(scrollView.frame.width, width)
            XCTAssertEqual(scroller.isHidden, contentHeight <= size.height)
            if !scroller.isHidden {
                XCTAssertEqual(measured, scrollView.contentSize.width)
                XCTAssertLessThan(measured, width)
            }
            return measured
        }
    }

    private func scrollView(in view: NSView) -> NSScrollView? {
        (view as? NSScrollView) ?? view.subviews.lazy.compactMap { self.scrollView(in: $0) }.first
    }
}

private final class WidthProbe {
    var width: CGFloat?
}
