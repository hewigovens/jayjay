import JayJayCore
import Observation
import Synchronization

@Observable
final class DiffStore {
    struct CachedDiff {
        let diff: FileDiff
        let content: DiffLoadedContent
        let key: String
        var loadError: String?
    }

    struct CacheKeyParts {
        let commitId: String?
        let rev: String?
        let compareFromRev: String?
        let ignoreWhitespace: Bool
        let syntaxAware: Bool
        let path: String
        let oldPath: String?
        let projectionKey: String
    }

    private let cache = DiffCache()
    @ObservationIgnored private var preloadTask: Task<Void, Never>?

    func cachedDiff(
        hunk: DiffHunk,
        rev: String?,
        commitId: String? = nil,
        compareFromRev: String? = nil,
        ignoreWhitespace: Bool = false,
        syntaxAware: Bool = false,
        projectionMode: DiffProjectionMode? = nil
    ) async -> CachedDiff? {
        guard !hunk.isSubmodulePlaceholder, !hunk.isContentFreeRenameOrCopy else { return nil }
        let key = Self.key(.init(
            hunk: hunk, rev: rev, commitId: commitId, compareFromRev: compareFromRev,
            ignoreWhitespace: ignoreWhitespace, syntaxAware: syntaxAware, projectionMode: projectionMode
        ))
        return await cache.get(key)
    }

    /// `commitId` is the immutable content hash used as the cache identity; `rev` (the mutable selection revision) is what jj resolves to fetch content, but keying on it would serve stale diffs after an amend/rebase reuses the id.
    func loadDiff(
        hunk: DiffHunk,
        rev: String?,
        commitId: String? = nil,
        repo: JayJayRepo?,
        compareFromRev: String? = nil,
        ignoreWhitespace: Bool = false,
        syntaxAware: Bool = false,
        projectionMode: DiffProjectionMode? = nil
    ) async -> CachedDiff? {
        guard let repo, !hunk.isSubmodulePlaceholder else { return nil }
        // A byte-identical rename has no content to load; loading by the new path alone would render every line as added.
        guard !hunk.isContentFreeRenameOrCopy else { return nil }

        let key = Self.key(.init(
            hunk: hunk, rev: rev, commitId: commitId, compareFromRev: compareFromRev,
            ignoreWhitespace: ignoreWhitespace, syntaxAware: syntaxAware, projectionMode: projectionMode
        ))

        if let cached = await cache.get(key) {
            return cached
        }

        var content = DiffLoadedContent(
            oldContent: hunk.oldContent,
            newContent: hunk.newContent,
            oldPreview: hunk.oldPreview,
            newPreview: hunk.newPreview,
            projection: hunk.projection,
            supportsFileEditor: hunk.supportsFileEditor
        )

        var loadError: String?
        let needsProjectionModeReload = hunk.projection != nil
            && projectionMode != nil
            && hunk.projection?.mode != projectionMode
        if Self.shouldLoadFileContent(
            oldContent: content.oldText,
            newContent: content.newText,
            projectionModeChanged: needsProjectionModeReload
        ) {
            let fetched = await loadFileContent(
                repo: repo, hunk: hunk, rev: rev, fromRev: compareFromRev,
                projectionMode: projectionMode
            )
            if case let .failure(error) = fetched {
                loadError = error.friendlyDescription
            }
            let loaded = (try? fetched.get()) ?? DiffLoadedContent(oldContent: "", newContent: "")
            content = DiffLoadedContent(
                oldContent: loaded.oldContent,
                newContent: loaded.newContent,
                oldPreview: content.oldPreview ?? loaded.oldPreview,
                newPreview: content.newPreview ?? loaded.newPreview,
                projection: loaded.projection,
                supportsFileEditor: loaded.supportsFileEditor
            )
        }

        let path = content.projection?.virtualPath ?? hunk.path
        let diff = await Task.detached {
            repo.computeNativeDiff(
                path: path, oldContent: content.oldText, newContent: content.newText,
                ignoreWhitespace: ignoreWhitespace, syntaxAware: syntaxAware
            )
        }.value

        let cached = CachedDiff(
            diff: diff,
            content: content,
            key: key,
            loadError: loadError
        )
        if loadError == nil {
            await cache.set(key, value: cached)
        }
        return cached
    }

    func preload(
        hunks: [DiffHunk],
        rev: String?,
        commitId: String? = nil,
        repo: JayJayRepo?,
        compareFromRev: String? = nil,
        ignoreWhitespace: Bool = false,
        syntaxAware: Bool = false,
        projectionMode: DiffProjectionMode? = nil,
        prepareSections: Bool = false
    ) {
        guard let repo, let rev else { return }
        // Cancel any in-flight preload so rapid commit navigation doesn't pile up detached tasks all racing the FFI.
        preloadTask?.cancel()
        // Past half the cache, warming more files would evict the first ones, which are read first.
        let budget = cache.budgetBytes / 2
        preloadTask = Task.detached(priority: .utility) { [weak self] in
            var preloaded = 0
            for hunk in hunks {
                if Task.isCancelled || preloaded > budget {
                    return
                }
                let loaded = await self?.loadDiff(
                    hunk: hunk, rev: rev, commitId: commitId, repo: repo,
                    compareFromRev: compareFromRev, ignoreWhitespace: ignoreWhitespace,
                    syntaxAware: syntaxAware, projectionMode: projectionMode
                )
                guard let loaded else { continue }
                preloaded += DiffCache.bytes(loaded)
                if prepareSections, loaded.loadError == nil, hunk.projection == nil,
                   loaded.diff.lines.count <= DiffSection.stackedLineLimit, !Task.isCancelled
                {
                    if let section = self?.cache.section(for: loaded.key) {
                        preloaded += DiffCache.displayBytes(section)
                        continue
                    }
                    let prepared = await DiffSectionLoadedDiff.prepare(loaded, hunk: hunk, ignoreWhitespace: ignoreWhitespace)
                    guard !Task.isCancelled else { return }
                    preloaded += DiffCache.displayBytes(prepared)
                    await self?.cache.prepare(loaded.key, section: prepared)
                }
            }
        }
    }

    func initialSection(
        hunk: DiffHunk, commitId: String, compareFromRev: String?, ignoreWhitespace: Bool, syntaxAware: Bool
    ) -> DiffSectionLoadedDiff? {
        guard hunk.projection == nil else { return nil }
        let key = Self.key(.init(
            hunk: hunk, rev: nil, commitId: commitId, compareFromRev: compareFromRev,
            ignoreWhitespace: ignoreWhitespace, syntaxAware: syntaxAware, projectionMode: nil
        ))
        return cache.section(for: key)
    }

    nonisolated static func key(_ parts: CacheKeyParts) -> String {
        let base = (parts.commitId?.isEmpty == false ? parts.commitId : parts.rev) ?? ""
        let identity = parts.compareFromRev.map { "\($0)→\(base)" } ?? base
        return "\(identity)|\(parts.ignoreWhitespace ? "iw" : "")|\(parts.syntaxAware ? "syntax" : "")|\(parts.projectionKey)|\(Localized.locale.identifier)|\(parts.oldPath ?? "")|\(parts.path)"
    }

    nonisolated static func shouldLoadFileContent(
        oldContent: String,
        newContent: String,
        projectionModeChanged: Bool
    ) -> Bool {
        (oldContent.isEmpty && newContent.isEmpty) || projectionModeChanged
    }

    nonisolated static func effectiveProjectionMode(
        hunk: DiffHunk,
        mode: DiffProjectionMode?
    ) -> DiffProjectionMode? {
        mode ?? hunk.projection?.mode
    }
}

extension DiffStore.CacheKeyParts {
    nonisolated init(
        hunk: DiffHunk, rev: String?, commitId: String?, compareFromRev: String?,
        ignoreWhitespace: Bool, syntaxAware: Bool, projectionMode: DiffProjectionMode?
    ) {
        self.init(
            commitId: commitId, rev: rev, compareFromRev: compareFromRev,
            ignoreWhitespace: ignoreWhitespace, syntaxAware: syntaxAware, path: hunk.path, oldPath: hunk.oldPath,
            projectionKey: projectionCacheIdentity(projection: hunk.projection, mode: projectionMode)
        )
    }
}

actor DiffCache {
    private var entries: [String: DiffStore.CachedDiff] = [:]
    private var order: [String] = [] // LRU recency; front = least recently used
    private var totalBytes = 0
    /// The lazy stack needs a synchronous initial value. Only the cache actor publishes and evicts prepared sections.
    nonisolated private let prepared = Mutex<[String: DiffSectionLoadedDiff]>([:])
    let budgetBytes: Int

    init(budgetBytes: Int = 64 * 1024 * 1024) {
        self.budgetBytes = budgetBytes
    }

    nonisolated func section(for key: String) -> DiffSectionLoadedDiff? {
        prepared.withLock { $0[key] }
    }

    func prepare(_ key: String, section: DiffSectionLoadedDiff) {
        guard entries[key] != nil, self.section(for: key) == nil else { return }
        prepared.withLock { $0[key] = section }
        totalBytes += Self.displayBytes(section)
        evict()
    }

    static func displayBytes(_ section: DiffSectionLoadedDiff) -> Int {
        (section.displayLines?.count ?? 0) * 2048
    }

    private func discardSection(_ key: String) {
        if let section = prepared.withLock({ $0.removeValue(forKey: key) }) {
            totalBytes -= Self.displayBytes(section)
        }
    }

    func get(_ key: String) -> DiffStore.CachedDiff? {
        guard let value = entries[key] else { return nil }
        touch(key)
        return value
    }

    func set(_ key: String, value: DiffStore.CachedDiff) {
        if let existing = entries[key] {
            discardSection(key)
            totalBytes -= Self.bytes(existing)
            order.removeAll { $0 == key }
        }
        entries[key] = value
        order.append(key)
        totalBytes += Self.bytes(value)
        evict()
    }

    private func touch(_ key: String) {
        order.removeAll { $0 == key }
        order.append(key)
    }

    /// Drop least-recently-used entries until under budget, always keeping the most recent one (so a single oversized file is still cached for its view).
    private func evict() {
        while totalBytes > budgetBytes, order.count > 1, let oldest = order.first {
            order.removeFirst()
            if let removed = entries.removeValue(forKey: oldest) {
                discardSection(oldest)
                totalBytes -= Self.bytes(removed)
            }
        }
    }

    /// An estimate: a rendered line holds its text again plus highlight spans, which outweigh the source text.
    static func bytes(_ diff: DiffStore.CachedDiff) -> Int {
        diff.content.oldText.utf8.count + diff.content.newText.utf8.count + diff.diff.lines.count * 2048
    }
}
