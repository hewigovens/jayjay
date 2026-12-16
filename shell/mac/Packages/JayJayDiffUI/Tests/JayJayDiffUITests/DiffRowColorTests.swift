import AppKit
import JayJayCore
@testable import JayJayDiffUI
import SwiftUI
import XCTest

@MainActor
final class DiffRowColorTests: XCTestCase {
    func testRowColorReachesTheGutterDividerAndTheTrailingEdge() throws {
        let diff = computeFileDiff(path: "a.txt", oldContent: "old\n", newContent: "new words\n", ignoreWhitespace: false)
        let theme = DiffPalettes.standard.colors(for: .light)

        try assertRowColor(theme.lineBg(.removed), in: NativeDiffView(diff: diff))
        try assertRowColor(theme.lineBg(.removed), in: SideBySideDiffView(diff: diff))
    }

    private func assertRowColor(_ color: NSColor, in view: some View) throws {
        let host = NSHostingView(rootView: view.environment(\.colorScheme, .light))
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 500, height: 120),
            styleMask: [.titled],
            backing: .buffered,
            defer: false
        )
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: .aqua)
        window.contentView = host
        defer { window.close() }
        host.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.25))

        let container = try XCTUnwrap(host.firstDescendant(DiffTextContainerView.self))
        let gutter = container.gutterScrollView.frame
        XCTAssertGreaterThan(gutter.width, 20)
        for (view, xs) in [
            (container.gutterTextView as NSView, [gutter.width - 1]),
            (container.textView as NSView, [1, container.textView.bounds.width - 1])
        ] {
            let bitmap = try XCTUnwrap(view.bitmapImageRepForCachingDisplay(in: view.bounds))
            view.cacheDisplay(in: view.bounds, to: bitmap)
            let scale = CGFloat(bitmap.pixelsWide) / view.bounds.width
            for x in xs {
                let pixel = try XCTUnwrap(bitmap.colorAt(x: Int(x * scale), y: Int(4 * scale))?.usingColorSpace(.sRGB))
                let expected = try XCTUnwrap(color.usingColorSpace(.sRGB))
                XCTAssertEqual(pixel.alphaComponent, 1, accuracy: 0.01, "x \(x) of \(type(of: view)) has no color")
                XCTAssertEqual(pixel.redComponent, expected.redComponent, accuracy: 0.03)
                XCTAssertEqual(pixel.greenComponent, expected.greenComponent, accuracy: 0.03)
            }
        }
    }
}

private extension NSView {
    func firstDescendant<T: NSView>(_ type: T.Type) -> T? {
        subviews.lazy.compactMap { $0 as? T ?? $0.firstDescendant(type) }.first
    }
}
