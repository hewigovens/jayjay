import AppKit
@testable import JayJay
import SwiftUI
import XCTest

@MainActor
final class DescriptionPreviewTests: XCTestCase {
    func testConfiguredFontReachesNativeDescriptionBody() throws {
        let family = try XCTUnwrap(AppSettings.FontFamily(rawValue: "menlo"))
        let window = NSWindow(
            contentRect: CGRect(x: 0, y: 0, width: 400, height: 200),
            styleMask: [.borderless], backing: .buffered, defer: false
        )
        window.isReleasedWhenClosed = false
        defer { window.close() }
        for size in [13.0, 20.0] {
            let body = DescriptionBodyPreview(
                text: "Readable description body",
                collapsedHeight: 80, expandedHeight: 180, expanded: false
            )
            .environment(\.jayjayTypography, Typography(interfaceFamily: family, interfaceSize: size))
            let host = NSHostingView(rootView: body)
            window.contentView = host
            window.layoutIfNeeded()
            runUntilMainRunLoopWaits()
            let scroll = try XCTUnwrap(descriptionScrollView(in: host))
            XCTAssertEqual(scroll.textView.font?.fontName, family.nsFont(size: size, monospaced: false).fontName)
            XCTAssertEqual(scroll.textView.font?.pointSize, CGFloat(size))
        }
    }

    func testExpansionKeepsDescriptionTextAtTheSameVerticalPosition() throws {
        let window = NSWindow(
            contentRect: CGRect(x: 0, y: 0, width: 600, height: 400),
            styleMask: [.borderless], backing: .buffered, defer: false
        )
        window.isReleasedWhenClosed = false
        defer { window.close() }
        func preview(expanded: Bool) -> some View {
            DescriptionPreview(
                description: "Summary\n\n" + String(repeating: "Long description text that wraps across several lines. ", count: 20),
                collapsedHeight: 80, expandedHeight: 180, expanded: expanded,
                onEdit: nil, onToggleExpansion: {},
                actions: { EmptyView() }, details: { Color.clear.frame(height: 120) }
            )
            .frame(width: 600, height: 400, alignment: .topLeading)
        }
        let host = NSHostingView(rootView: preview(expanded: false))
        window.contentView = host
        var positions: [CGFloat] = []
        for expanded in [false, true, false] {
            host.rootView = preview(expanded: expanded)
            window.layoutIfNeeded()
            runUntilMainRunLoopWaits()
            let scroll = try XCTUnwrap(descriptionScrollView(in: host))
            positions.append(scroll.textView.convert(.zero, to: nil).y)
        }
        XCTAssertEqual(positions[0], positions[1], accuracy: 0.5)
        XCTAssertEqual(positions[0], positions[2], accuracy: 0.5)
    }

    func testAWrappedTitleKeepsItsHeightInAShortPane() {
        func height(actionsWidth: CGFloat) -> CGFloat {
            let preview = DescriptionPreview(
                description: "A summary that fits its row until the actions beside it need the room",
                collapsedHeight: 80, expandedHeight: 180, expanded: true,
                onEdit: {}, onToggleExpansion: {},
                actions: { Color.clear.frame(width: actionsWidth, height: 20) }, details: { EmptyView() }
            )
            return NSHostingController(rootView: preview).sizeThatFits(in: CGSize(width: 1000, height: 20)).height
        }
        XCTAssertGreaterThan(height(actionsWidth: 400), height(actionsWidth: 10) + 10)
    }

    func testTextGivesWayToTheTitleAndDetailsWhenHeightIsLimited() {
        func height(limit: CGFloat?) -> CGFloat {
            let preview = DescriptionPreview(
                description: "A summary that wraps onto several lines in a narrow pane beside the actions\n\n"
                    + String(repeating: "A line of the message.\n", count: 60),
                collapsedHeight: 80, expandedHeight: 600, maximumHeight: limit, expanded: true,
                onEdit: {}, onToggleExpansion: {},
                actions: { Color.clear.frame(width: 200, height: 20) }, details: { Color.clear.frame(height: 200) }
            )
            let host = NSHostingView(rootView: preview.frame(width: 500).fixedSize())
            let window = NSWindow(contentRect: .init(x: 0, y: 0, width: 500, height: 1000), styleMask: [], backing: .buffered, defer: false)
            window.contentView = host
            for _ in 0 ..< 3 {
                host.layoutSubtreeIfNeeded()
                RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.02))
            }
            return host.fittingSize.height
        }
        XCTAssertGreaterThan(height(limit: nil), 800)
        XCTAssertLessThanOrEqual(height(limit: 500), 500)
        XCTAssertGreaterThan(height(limit: 500), 450)
    }

    private func descriptionScrollView(in view: NSView) -> DescriptionScrollView? {
        if let scroll = view as? DescriptionScrollView {
            return scroll
        }
        return view.subviews.lazy.compactMap { self.descriptionScrollView(in: $0) }.first
    }

    func testTextLayoutUpdatesForWidthAndFontAndPreservesSelectionDuringSizing() {
        let view = DescriptionScrollView()
        view.frame = CGRect(x: 0, y: 0, width: 400, height: 180)
        let text = String(repeating: "A description with enough words to wrap at narrow widths.\n", count: 100)
        view.setDescription(text, font: .monospacedSystemFont(ofSize: 13, weight: .regular))
        let wide = view.contentHeight(for: 600)
        let narrow = view.contentHeight(for: 200)
        XCTAssertGreaterThan(narrow, wide)

        let selection = NSRange(location: 8, length: 12)
        view.textView.setSelectedRange(selection)
        view.setFrameSize(CGSize(width: 200, height: 180))
        view.layoutSubtreeIfNeeded()
        view.contentView.scroll(to: CGPoint(x: 0, y: 80))
        view.setDescription(text, font: .monospacedSystemFont(ofSize: 13, weight: .regular))
        XCTAssertEqual(view.contentHeight(for: 200), narrow)
        XCTAssertEqual(view.textView.selectedRange(), selection)
        XCTAssertEqual(view.contentView.bounds.origin.y, 80)

        view.setDescription(text, font: .monospacedSystemFont(ofSize: 24, weight: .regular))
        XCTAssertGreaterThan(view.contentHeight(for: 200), narrow)
        view.setDescription("Short", font: .monospacedSystemFont(ofSize: 13, weight: .regular))
        XCTAssertLessThan(view.contentHeight(for: 200), 32)
        XCTAssertEqual(view.contentView.bounds.origin.y, 0)
    }
}
