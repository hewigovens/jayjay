import AppKit
@testable import JayJay
import Synchronization
import XCTest

@MainActor
final class AvatarStoreTests: XCTestCase {
    func testCancelledRequestBetweenLiveRequestsSkipsItsResolver() async {
        let store = AvatarStore()
        let resolved = Mutex<[Int]>([])

        // Enqueue all three on the main actor before yielding to the queue.
        func enqueue(_ id: Int) -> Task<Void, Never> {
            Task.immediate {
                await store.load {
                    resolved.withLock { $0.append(id) }
                    return nil
                }
            }
        }

        let first = enqueue(1)
        let middle = enqueue(2)
        let last = enqueue(3)
        middle.cancel()
        await first.value
        await middle.value
        await last.value

        XCTAssertEqual(resolved.withLock { $0 }, [1, 3])
    }

    func testVisibleRowsShareUpgradesAndKeepTheLastImageOnFailure() async throws {
        let key = UUID().uuidString
        let first = AvatarStore.shared(key: key)
        let second = AvatarStore.shared(key: key)
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(key)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let fallback = dir.appendingPathComponent("fallback.tiff")
        let photo = dir.appendingPathComponent("photo.tiff")
        let data = try XCTUnwrap(NSImage(systemSymbolName: "person", accessibilityDescription: nil)?.tiffRepresentation)
        try data.write(to: fallback)
        try data.write(to: photo)

        await first.load { fallback.path }
        let initial = try XCTUnwrap(first.image)
        await second.load { photo.path }
        let upgraded = try XCTUnwrap(first.image)
        XCTAssertFalse(initial === upgraded)
        await first.load { nil }
        XCTAssertTrue(first.image === upgraded)
    }
}
