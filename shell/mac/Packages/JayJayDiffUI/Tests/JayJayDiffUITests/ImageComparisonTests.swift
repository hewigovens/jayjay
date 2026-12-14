import AppKit
import JayJayCore
@testable import JayJayDiffUI
import SwiftUI
import XCTest

@MainActor
final class ImageComparisonTests: XCTestCase {
    private var directory: URL!
    private var windows: [NSWindow] = []

    override func setUpWithError() throws {
        directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    }

    override func tearDown() {
        windows.forEach { $0.close() }
        try? FileManager.default.removeItem(at: directory)
    }

    private func write(_ name: String, _ color: NSColor, _ width: Int, pixelsPerPoint: CGFloat = 1) throws -> String {
        let path = directory.appendingPathComponent(name)
        let rep = try XCTUnwrap(NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: width,
            pixelsHigh: 300,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0
        ))
        let context = try XCTUnwrap(NSGraphicsContext(bitmapImageRep: rep))
        context.cgContext.setFillColor(color.cgColor)
        context.cgContext.fill(CGRect(origin: .zero, size: rep.size))
        rep.size = NSSize(width: rep.size.width / pixelsPerPoint, height: rep.size.height / pixelsPerPoint)
        try XCTUnwrap(rep.representation(using: .png, properties: [:])).write(to: path)
        return path.path
    }

    private func host<Content: View>(_ view: Content) -> NSHostingView<Content> {
        let host = NSHostingView(rootView: view)
        let window = NSWindow(contentRect: host.bounds, styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        window.orderBack(nil)
        windows.append(window)
        return host
    }

    private func find<T: NSView>(_ type: T.Type, in view: NSView) -> T? {
        findAll(type, in: view).first
    }

    private func findAll<T: NSView>(_ type: T.Type, in view: NSView) -> [T] {
        (view as? T).map { [$0] } ?? view.subviews.flatMap { findAll(type, in: $0) }
    }

    private func waitForImages(_ count: Int, in host: NSView) {
        let deadline = Date().addingTimeInterval(3)
        while findAll(ZoomableImageScrollView.self, in: host).count < count, Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
    }

    private func comparisonView(in host: NSView) throws -> ZoomableImageScrollView {
        let deadline = Date().addingTimeInterval(3)
        while find(ZoomableImageScrollView.self, in: host)?.comparison == nil, Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        return try XCTUnwrap(find(ZoomableImageScrollView.self, in: host))
    }

    func testOverlayKeepsAHighDensityImageAtItsPointSize() throws {
        let diff = try ImageDiffView(
            oldPath: write("old.png", .red, 200, pixelsPerPoint: 2),
            newPath: write("new.png", .blue, 200, pixelsPerPoint: 2),
            hunkType: .modified,
            mode: .swipe
        )
        let host = host(diff.frame(width: 560, height: 420))
        let scroll = try comparisonView(in: host)
        let bitmap = try XCTUnwrap(host.bitmapImageRepForCachingDisplay(in: host.bounds))
        host.cacheDisplay(in: host.bounds, to: bitmap)
        let center = scroll.convert(NSPoint(x: scroll.bounds.midX, y: scroll.bounds.midY), to: host)
        let pixels = CGFloat(bitmap.pixelsWide) / host.bounds.width
        func isRed(_ offset: CGFloat) throws -> Bool {
            let color = try XCTUnwrap(bitmap.colorAt(x: Int((center.x + offset) * pixels), y: Int(center.y * pixels)))
            return color.redComponent > 0.9 && color.blueComponent < 0.5
        }
        XCTAssertTrue(try isRed(-30))
        XCTAssertFalse(try isRed(-80))
    }

    func testRenameComparesBothSidesOnlyWhenItsBytesChanged() throws {
        let red = try write("red.png", .red, 400)
        let renamedRed = try write("red.jpeg", .red, 400)
        let blue = try write("blue.png", .blue, 400)
        for (oldPath, newPath, panes) in [(red, blue, 2), (red, red, 1), (red, renamedRed, 1), (nil, blue, 1)] {
            let host = host(ImageDiffView(oldPath: oldPath, newPath: newPath, hunkType: .renamed).frame(width: 560, height: 420))
            waitForImages(panes, in: host)
            XCTAssertEqual(findAll(ZoomableImageScrollView.self, in: host).count, panes, "\(oldPath ?? "nil") to \(newPath)")
        }
    }

    func testSelectingAnotherFileNeverShowsThePreviousImages() throws {
        func diff(_ old: String, _ new: String) -> some View {
            ImageDiffView(oldPath: old, newPath: new, hunkType: .modified).frame(width: 560, height: 420)
        }
        let host = try host(diff(write("a-old.png", .red, 400), write("a-new.png", .blue, 400)))
        waitForImages(2, in: host)
        XCTAssertEqual(findAll(ZoomableImageScrollView.self, in: host).count, 2)

        host.rootView = try diff(write("b-old.png", .green, 480), write("b-new.png", .yellow, 480))
        host.layoutSubtreeIfNeeded()
        XCTAssertTrue(findAll(ZoomableImageScrollView.self, in: host).isEmpty)
        waitForImages(2, in: host)
        XCTAssertEqual(findAll(ZoomableImageCanvas.self, in: host).map { $0.image?.size.width }, [480, 480])
    }

    func testSwipeDragInZoomedPreview() throws {
        let diff = try ImageDiffView(oldPath: write("old.png", .red, 400), newPath: write("new.png", .blue, 480), hunkType: .modified, mode: .swipe)
        let host = host(diff.frame(width: 560, height: 420))
        let window = try XCTUnwrap(host.window)
        let scroll = try comparisonView(in: host)
        let divider = try XCTUnwrap(find(ImageDiffDivider.MouseView.self, in: host))
        XCTAssertEqual(scroll.comparison?.mode, .swipe)
        scroll.follow(magnification: 2, center: CGPoint(x: 0.6, y: 0.5))
        func drag(_ distance: CGFloat) throws {
            let start = divider.convert(NSPoint(x: divider.bounds.midX, y: divider.bounds.midY), to: nil)
            for (type, dx) in [(NSEvent.EventType.leftMouseDown, 0.0), (.leftMouseDragged, distance), (.leftMouseUp, distance)] {
                try window.sendEvent(XCTUnwrap(NSEvent.mouseEvent(
                    with: type,
                    location: NSPoint(x: start.x + dx, y: start.y),
                    modifierFlags: [],
                    timestamp: ProcessInfo.processInfo.systemUptime,
                    windowNumber: window.windowNumber,
                    context: nil,
                    eventNumber: 0,
                    clickCount: 1,
                    pressure: 0
                )))
            }
            RunLoop.main.run(until: Date().addingTimeInterval(0.15))
        }
        try drag(48)
        XCTAssertEqual(scroll.magnification, 2)
        XCTAssertEqual(try XCTUnwrap(scroll.comparison).fraction, 0.5 + 48 / scroll.bounds.width, accuracy: 0.005)
        let bitmap = try XCTUnwrap(host.bitmapImageRepForCachingDisplay(in: host.bounds))
        host.cacheDisplay(in: host.bounds, to: bitmap)
        let y = bitmap.pixelsHigh / 2
        let center = divider.convert(NSPoint(x: divider.bounds.midX, y: divider.bounds.midY), to: host)
        let x = Int(center.x * CGFloat(bitmap.pixelsWide) / host.bounds.width)
        XCTAssertGreaterThan(try XCTUnwrap(bitmap.colorAt(x: x - 6, y: y)).redComponent, 0.9)
        XCTAssertGreaterThan(try XCTUnwrap(bitmap.colorAt(x: x + 6, y: y)).blueComponent, 0.9)

        try drag(800)
        XCTAssertEqual(scroll.comparison?.fraction, 1)
        try drag(-800)
        XCTAssertEqual(scroll.comparison?.fraction, 0)
    }
}
