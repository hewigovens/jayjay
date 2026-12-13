@testable import JayJay
import JayJayCore
import XCTest

final class ReviewSnapshotCacheTests: XCTestCase {
    func testResolvesEmptySnapshotsAndDropsSupersededFileIdentities() {
        let cache = ReviewSnapshotCache()
        let old = ReviewSnapshotKey(path: "a", identity: "old")
        let new = ReviewSnapshotKey(path: "a", identity: "new")
        let snapshot = ReviewFileSnapshot(algorithmVersion: 1, fingerprints: [.init(digest: "group")])
        XCTAssertTrue(cache.record(snapshot, for: old))
        XCTAssertFalse(cache.record(snapshot, for: old))
        XCTAssertEqual(cache[old], snapshot)
        XCTAssertFalse(cache.isResolved(new))
        cache.record(nil, for: new)
        cache.retain([new])
        XCTAssertTrue(cache.isResolved(new))
        XCTAssertNil(cache[new])
        XCTAssertFalse(cache.isResolved(old))
        XCTAssertNil(cache[old])
    }
}
