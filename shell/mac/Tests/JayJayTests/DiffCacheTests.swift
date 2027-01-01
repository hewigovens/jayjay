@testable import JayJay
import JayJayCore
import XCTest

final class DiffCacheTests: XCTestCase {
    // MARK: - Content-addressed key

    func testKeyUsesCommitIdOverRev() {
        // Same working-copy rev, different content hash (e.g. after an edit/amend) must produce different keys so a stale diff is never served.
        let a = key(commitId: "c1", rev: "@", ignoreWhitespace: false)
        let b = key(commitId: "c2", rev: "@", ignoreWhitespace: false)
        XCTAssertNotEqual(a, b)
    }

    func testKeyIgnoresRevWhenCommitIdPresent() {
        // A change keeps its content hash across selection-revision spellings.
        let a = key(commitId: "c1", rev: "abc", ignoreWhitespace: false)
        let b = key(commitId: "c1", rev: "xyz", ignoreWhitespace: false)
        XCTAssertEqual(a, b)
    }

    func testKeyFallsBackToRevWhenCommitIdMissing() {
        let a = key(commitId: nil, rev: "r1", ignoreWhitespace: false)
        let b = key(commitId: "", rev: "r1", ignoreWhitespace: false)
        XCTAssertEqual(a, b, "empty commit id should fall back to rev")
    }

    func testKeyDistinguishesWhitespaceMode() {
        let on = key(commitId: "c1", rev: nil, ignoreWhitespace: true)
        let off = key(commitId: "c1", rev: nil, ignoreWhitespace: false)
        XCTAssertNotEqual(on, off)
    }

    func testKeyDistinguishesRenameSource() {
        let added = key(commitId: "c1", rev: nil, ignoreWhitespace: false)
        let renamed = key(commitId: "c1", rev: nil, oldPath: "old/f", ignoreWhitespace: false)
        XCTAssertNotEqual(added, renamed, "a file paired with its rename source would reuse the diff loaded while it was listed as added")
    }

    func testKeyDistinguishesCompareSide() {
        let plain = key(commitId: "c1", rev: nil, compareFromRev: nil, ignoreWhitespace: false)
        let compare = key(commitId: "c1", rev: nil, compareFromRev: "c0", ignoreWhitespace: false)
        XCTAssertNotEqual(plain, compare)
    }

    func testKeyDistinguishesProjectionMode() {
        let processed = key(
            commitId: "c1", rev: nil, ignoreWhitespace: false,
            projectionKey: "ipynb:v1:processed"
        )
        let raw = key(
            commitId: "c1", rev: nil, ignoreWhitespace: false,
            projectionKey: "ipynb:v1:raw"
        )
        XCTAssertNotEqual(processed, raw)
    }

    func testProjectionModeChangeReloadsEvenWithInlineContent() {
        XCTAssertTrue(DiffStore.shouldLoadFileContent(
            oldContent: "processed old",
            newContent: "processed new",
            projectionModeChanged: true
        ))
    }

    func testInlineContentDoesNotReloadWhenProjectionModeIsUnchanged() {
        XCTAssertFalse(DiffStore.shouldLoadFileContent(
            oldContent: "old",
            newContent: "new",
            projectionModeChanged: false
        ))
    }

    func testDefaultProjectionModeUsesHunkProjectionMode() {
        let rawHunk = projectedHunk(mode: .raw)

        XCTAssertEqual(DiffStore.effectiveProjectionMode(hunk: rawHunk, mode: nil), .raw)
        XCTAssertEqual(DiffStore.effectiveProjectionMode(hunk: rawHunk, mode: .processed), .processed)
        XCTAssertNil(DiffStore.effectiveProjectionMode(hunk: plainHunk(), mode: nil))
    }

    func testFailedContentLoadIsNotCached() async throws {
        let directory = FileManager.default.temporaryDirectory
            .appending(path: "jayjay-diff-store-tests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        try initJjGitRepo(path: directory.path)
        let repo = try JayJayRepo.open(path: directory.path)
        let store = DiffStore()
        let hunk = plainHunk()

        let loaded = await store.loadDiff(hunk: hunk, rev: "no-such-revision", commitId: "c1", repo: repo)

        XCTAssertNotNil(loaded?.loadError)
        let cached = await store.cachedDiff(hunk: hunk, rev: "no-such-revision", commitId: "c1")
        XCTAssertNil(cached, "a failed fetch must be retried, not served as an empty diff")
    }

    func testSyntaxEmphasisSurvivesModeSwitchesAndStackedPreload() async throws {
        let directory = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        try initJjGitRepo(path: directory.path)
        let repo = try JayJayRepo.open(path: directory.path)
        let store = DiffStore()
        let hunk = testHunk(
            path: "connect.rs",
            oldContent: "fn f() {\n    connect(host, 8080, true);\n}\n",
            newContent: "fn f() {\n    connect(\n        host, 9090, true,\n    );\n}\n",
            projection: nil
        )
        func emphasis(_ syntaxAware: Bool) async throws -> String {
            let loaded = await store.loadDiff(hunk: hunk, rev: "@", commitId: "c1", repo: repo, syntaxAware: syntaxAware)
            return try XCTUnwrap(loaded).diff.lines.flatMap(\.spans).filter { $0.style == .added }.map(\.text).joined()
        }
        let standard = try await emphasis(false)
        let refined = try await emphasis(true)
        let restored = try await emphasis(false)
        XCTAssertEqual(refined, "9090,")
        XCTAssertNotEqual(standard, refined)
        XCTAssertEqual(restored, standard)

        func section(_ commit: String = "c1", syntax: Bool = true) -> DiffSectionLoadedDiff? {
            store.initialSection(hunk: hunk, commitId: commit, compareFromRev: nil, ignoreWhitespace: false, syntaxAware: syntax)
        }
        store.preload(hunks: [hunk], rev: "@", commitId: "c1", repo: repo, syntaxAware: true, prepareSections: true)
        for _ in 0 ..< 200 where section() == nil {
            try await Task.sleep(for: .milliseconds(10))
        }
        let loaded = try XCTUnwrap(section())
        let spans = try XCTUnwrap(loaded.displayLines).flatMap(\.spans)
        XCTAssertEqual(spans.filter { $0.style == .added }.map(\.text).joined(), refined)
        XCTAssertNotNil(loaded.reviewQuery)
        XCTAssertNil(section("c2"))
        XCTAssertNil(section(syntax: false))
    }

    // MARK: - LRU eviction

    func testPreparedSectionSharesTheDiffBudgetAndCannotOutliveItsEntry() async {
        let cached = entry(bytes: 10)
        let loaded = DiffSectionLoadedDiff(
            path: "b",
            displayLines: [DiffLine(
                oldLineNumber: nil, newLineNumber: 1, style: .added, spans: [],
                conflictKind: .none, noEofNewline: false, contextRegion: nil
            )],
            content: cached.content
        )
        let cache = DiffCache(budgetBytes: 100)
        await cache.set("a", value: entry(bytes: 10))
        await cache.set("b", value: cached)
        await cache.prepare("b", section: loaded)
        let evicted = await cache.get("a")
        XCTAssertNil(evicted)
        XCTAssertNotNil(cache.section(for: "b"))
        await cache.set("c", value: entry(bytes: 10))
        XCTAssertNil(cache.section(for: "b"))
        await cache.prepare("b", section: loaded)
        XCTAssertNil(cache.section(for: "b"))
    }

    func testEvictsLeastRecentlyUsedPastBudget() async {
        let cache = DiffCache(budgetBytes: 100)
        await cache.set("A", value: entry(bytes: 60))
        await cache.set("B", value: entry(bytes: 30)) // total 90, both fit

        let a = await cache.get("A") // touch A so B is now least recently used
        XCTAssertNotNil(a)

        await cache.set("C", value: entry(bytes: 30)) // total 120 > 100, evict LRU (B)

        let evicted = await cache.get("B")
        let keptA = await cache.get("A")
        let keptC = await cache.get("C")
        XCTAssertNil(evicted, "B was least recently used and should be evicted")
        XCTAssertNotNil(keptA)
        XCTAssertNotNil(keptC)
    }

    func testKeepsSingleEntryLargerThanBudget() async {
        let cache = DiffCache(budgetBytes: 100)
        await cache.set("big", value: entry(bytes: 500))
        let stored = await cache.get("big")
        XCTAssertNotNil(stored, "the only entry is kept even when it exceeds the budget")
    }

    // MARK: - Fixtures

    private func entry(bytes: Int) -> DiffStore.CachedDiff {
        DiffStore.CachedDiff(
            diff: FileDiff(path: "f", language: "", lines: [], whitespaceOnlyHidden: false),
            content: DiffLoadedContent(
                oldContent: "",
                newContent: String(repeating: "x", count: bytes)
            ),
            key: "f"
        )
    }

    private func plainHunk() -> DiffHunk {
        testHunk(projection: nil)
    }

    private func projectedHunk(mode: DiffProjectionMode) -> DiffHunk {
        testHunk(projection: testProjection(
            mode: mode,
            virtualPath: mode == .raw ? "results.sarif" : "results.sarif.md"
        ))
    }

    private func key(
        commitId: String?,
        rev: String?,
        compareFromRev: String? = nil,
        oldPath: String? = nil,
        ignoreWhitespace: Bool,
        projectionKey: String = "raw"
    ) -> String {
        DiffStore.key(DiffStore.CacheKeyParts(
            commitId: commitId,
            rev: rev,
            compareFromRev: compareFromRev,
            ignoreWhitespace: ignoreWhitespace,
            syntaxAware: false,
            path: "f",
            oldPath: oldPath,
            projectionKey: projectionKey
        ))
    }
}
