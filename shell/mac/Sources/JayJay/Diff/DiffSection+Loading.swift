import JayJayCore
import SwiftUI

extension DiffSection {
    var shouldShowBlockingProgress: Bool {
        Self.shouldShowBlockingProgress(
            isComputing: isComputing,
            hasCurrentDiff: hasCurrentRenderableDiff
        )
    }

    var hasCurrentRenderableDiff: Bool {
        Self.hasCurrentRenderableDiff(
            loadedPath: loadedPath,
            hunkPath: hunk.path,
            hasRenderedDiff: fileDiff != nil,
            loadedProjectionMode: loadedProjection?.mode,
            requestedProjectionMode: projectionRequestMode,
            projectionFailed: loadedProjection?.diagnostics.isEmpty == false
        )
    }

    nonisolated static func hasCurrentRenderableDiff(
        loadedPath: String?,
        hunkPath: String,
        hasRenderedDiff: Bool,
        loadedProjectionMode: DiffProjectionMode?,
        requestedProjectionMode: DiffProjectionMode?,
        projectionFailed: Bool = false
    ) -> Bool {
        // A failed projection answers a processed request with its raw source and diagnostics.
        loadedPath == hunkPath
            && hasRenderedDiff
            && (loadedProjectionMode == requestedProjectionMode || projectionFailed)
    }

    nonisolated static func shouldShowBlockingProgress(
        isComputing: Bool,
        hasCurrentDiff: Bool
    ) -> Bool {
        isComputing && !hasCurrentDiff
    }

    func computeDiffAsync() async {
        // Captured at compute start so the key names the basis this diff was computed under, not the controls at a later click.
        let syntaxAware = settings.syntaxAwareDiff
        let basis = DiffStore.key(.init(
            hunk: hunk, rev: rev, commitId: commitId, compareFromRev: compareFromRev,
            ignoreWhitespace: settings.ignoreWhitespace, syntaxAware: syntaxAware, projectionMode: projectionRequestMode
        ))
        if fitsContent, !isComputing, loadedDiff?.basis == basis {
            publishReviewSnapshot()
            return
        }
        loadError = nil
        if let content = placeholderContent {
            resetContextExpansion()
            loadedDiff = DiffSectionLoadedDiff(
                path: hunk.path,
                fileDiff: nil,
                displayLines: nil,
                displayGroups: nil,
                content: content,
                basis: nil
            )
            isComputing = false
            return
        }

        let path = hunk.path
        let requestedProjectionMode = projectionRequestMode
        if let cached = await diffStore.cachedDiff(
            hunk: hunk, rev: rev, commitId: commitId,
            compareFromRev: compareFromRev,
            ignoreWhitespace: settings.ignoreWhitespace, syntaxAware: syntaxAware,
            projectionMode: requestedProjectionMode
        ) {
            await applyLoaded(cached, path: path)
            isComputing = false
            return
        }

        isComputing = true
        if !Self.hasCurrentRenderableDiff(
            loadedPath: loadedPath,
            hunkPath: path,
            hasRenderedDiff: fileDiff != nil,
            loadedProjectionMode: loadedProjection?.mode,
            requestedProjectionMode: requestedProjectionMode
        ) {
            clearLoadedContent()
        }

        if let cached = await diffStore.loadDiff(
            hunk: hunk, rev: rev, commitId: commitId, repo: repo,
            compareFromRev: compareFromRev,
            ignoreWhitespace: settings.ignoreWhitespace, syntaxAware: syntaxAware,
            projectionMode: requestedProjectionMode
        ) {
            if let error = cached.loadError {
                guard !Task.isCancelled, hunk.path == path else { return }
                clearLoadedContent()
                loadError = error
            } else {
                await applyLoaded(cached, path: path)
            }
        }
        isComputing = false
    }

    private var placeholderContent: DiffLoadedContent? {
        if hunk.isSubmodulePlaceholder {
            return DiffLoadedContent(oldContent: hunk.oldContent, newContent: hunk.newContent)
        }
        if hunk.isContentFreeRenameOrCopy {
            return DiffLoadedContent()
        }
        return nil
    }

    private func applyLoaded(
        _ cached: DiffStore.CachedDiff,
        path: String
    ) async {
        let prepared = await DiffSectionLoadedDiff.prepare(
            cached,
            hunk: hunk,
            ignoreWhitespace: settings.ignoreWhitespace
        )
        guard !Task.isCancelled, hunk.path == path else { return }
        apply(prepared)
    }

    private func clearLoadedContent() {
        resetContextExpansion()
        loadedDiff = nil
    }

    private func apply(_ prepared: DiffSectionLoadedDiff) {
        resetContextExpansion()
        loadedDiff = prepared
        publishReviewSnapshot()
    }

    private func publishReviewSnapshot() {
        onReviewSnapshotLoaded?(hunk, loadedDiff?.reviewQuery?.snapshot)
        refreshActiveNotes()
    }

    func resetContextExpansion() {
        contextExpansion.reset()
        contextExpansionDisplay.reset()
    }
}
