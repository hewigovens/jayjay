import AppKit
@testable import JayJay
import SwiftUI
import XCTest

@MainActor
final class WindowConfiguratorTests: XCTestCase {
    func testConfiguresAWindowThatTakesTheContentLater() {
        _ = NSApplication.shared
        var configured: [NSWindow] = []
        let host = NSHostingView(rootView: Color.clear.background(WindowConfigurator { configured.append($0) }))
        host.frame = NSRect(x: 0, y: 0, width: 100, height: 100)
        host.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        XCTAssertTrue(configured.isEmpty)

        let window = NSWindow(contentRect: host.frame, styleMask: [.titled], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        defer { window.close() }
        window.contentView = host
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))

        XCTAssertEqual(configured, [window])
    }
}
