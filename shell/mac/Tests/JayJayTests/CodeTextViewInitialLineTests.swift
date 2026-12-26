import AppKit
@testable import JayJay
import SwiftUI
import XCTest

@MainActor
final class CodeTextViewInitialLineTests: XCTestCase {
    private final class Model: ObservableObject {
        @Published var line: UInt32 = 1
    }

    private struct Host: View {
        @ObservedObject var model: Model
        let text: String

        var body: some View {
            CodeTextView(path: "a.swift", text: .constant(text), isEditable: false, initialLine: model.line, showsLineNumbers: true)
                .id(model.line)
                .frame(width: 400, height: 200)
        }
    }

    func testEachLineOpensAtItsStart() throws {
        let long = "func " + String(repeating: "aVeryLongName", count: 60) + "()"
        let model = Model()
        let host = NSHostingView(rootView: Host(model: model, text: Array(repeating: long, count: 200).joined(separator: "\n")))
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 200), styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer { window.close() }
        window.contentView = host
        for line: UInt32 in [1, 101] {
            model.line = line
            for _ in 0 ..< 5 {
                RunLoop.main.run(until: Date().addingTimeInterval(0.02))
                host.layoutSubtreeIfNeeded()
            }
            let editor = try XCTUnwrap(host.descendants.compactMap { $0 as? NSTextView }.first)
            let ruler = try XCTUnwrap(editor.enclosingScrollView?.verticalRulerView)
            let start = try XCTUnwrap(editor.layoutManager).location(forGlyphAt: editor.selectedRange().location).x + editor.textContainerOrigin.x
            let rulerEdge = editor.convert(NSPoint(x: ruler.bounds.maxX, y: 0), from: ruler).x
            XCTAssertGreaterThanOrEqual(start, rulerEdge, "The line numbers cover the start of line \(line)")
        }
    }
}
