import AppKit
import JayJayCore
import SwiftUI

@Observable
final class EvologViewModel {
    private(set) var entries: [EvologEntry]
    let changeId: String
    let repo: JayJayRepo?
    let diffStore: DiffStore

    private(set) var hideSnapshots = true
    private var expandedVersions: Set<String> = []
    private(set) var selection = OrderedSelection(selected: [], primary: nil, anchor: nil)
    var interdiffDetail: ChangeDetail?
    var interdiffLoading = false
    var interdiffError: String?
    private var preferredPath: String?
    var selectedPath: String?
    private(set) var fileDiff: EvologFileDiff?
    var fileLoading = false
    var fileError: String?
    private(set) var comparisonReversed = false

    var headCommitId: String? {
        entries.first?.commitId.id
    }

    var displayedRows: [EvologRow] {
        evologRows(
            entries: entries,
            hideSnapshots: hideSnapshots,
            expandedRuns: entries.indices.filter { expandedVersions.contains(entries[$0].commitId.id) }.map(UInt32.init)
        )
    }

    var isComparing: Bool {
        !selection.selected.isEmpty
    }

    func isSelected(_ row: EvologRow) -> Bool {
        selection.selected.contains(version(of: row))
    }

    private func version(of row: EvologRow) -> String {
        entries[row.actionIndex].commitId.id
    }

    var selectedFromCommitId: String? {
        selectedEndpoints?.from
    }

    var selectedToCommitId: String? {
        selectedEndpoints?.to
    }

    var canReverseComparison: Bool {
        guard let endpoints = chronologicalEndpoints else { return false }
        return endpoints.from != endpoints.to
    }

    init(entries: [EvologEntry], changeId: String, repo: JayJayRepo?, diffStore: DiffStore) {
        self.entries = entries
        self.changeId = changeId
        self.repo = repo
        self.diffStore = diffStore
    }

    func setHideSnapshots(_ hide: Bool) {
        guard hideSnapshots != hide else { return }
        hideSnapshots = hide
        guard hide else { return }

        let previousFrom = selectedFromCommitId
        let previousTo = selectedToCommitId
        expandedVersions.removeAll()
        let rows = displayedRows
        retargetSelection { id in
            guard let index = entries.firstIndex(where: { $0.commitId.id == id }) else { return nil }
            return rows.first { $0.range.contains(index) }.map(version(of:))
        }
        if previousFrom != selectedFromCommitId || previousTo != selectedToCommitId {
            loadInterdiff()
        }
    }

    /// A new version keeps the open comparison, so its diff stays on screen until the updated one arrives.
    func show(_ entries: [EvologEntry]) {
        let previousFrom = selectedFromCommitId
        let previousTo = selectedToCommitId
        // The newest snapshot joins the collapsed run below it once a newer version exists.
        expandedVersions.formUnion(selection.selected)
        self.entries = entries
        let versions = Set(entries.map(\.commitId.id))
        retargetSelection { versions.contains($0) ? $0 : nil }
        if previousFrom != selectedFromCommitId || previousTo != selectedToCommitId {
            refreshInterdiff()
        }
    }

    private func retargetSelection(_ retarget: (String) -> String?) {
        selection = orderedSelection(
            selected: selection.selected.compactMap(retarget),
            primary: selection.primary.flatMap(retarget),
            anchor: selection.anchor.flatMap(retarget)
        )
    }

    func select(_ row: EvologRow, click: SelectionClick) {
        selection = applyPairSelectionClick(
            selection: selection,
            click: click,
            id: version(of: row),
            order: displayedRows.map(version(of:))
        )
        comparisonReversed = false
        if row.isCollapsedRun {
            expandedVersions.insert(version(of: row))
        }
        loadInterdiff()
    }

    func reverseComparison() {
        guard canReverseComparison else { return }
        comparisonReversed.toggle()
        loadInterdiff()
    }

    private var chronologicalEndpoints: (from: String, to: String)? {
        let versions = orderedSelectionIds(selection: selection, order: entries.map(\.commitId.id))
        guard let newest = versions.first, let oldest = versions.last else { return nil }
        return (oldest, versions.count > 1 ? newest : headCommitId ?? newest)
    }

    private var selectedEndpoints: (from: String, to: String)? {
        guard let endpoints = chronologicalEndpoints else { return nil }
        return comparisonReversed ? (from: endpoints.to, to: endpoints.from) : endpoints
    }

    func loadInterdiff() {
        clearFiles()
        refreshInterdiff()
    }

    private func clearFiles() {
        fileDiff = nil
        selectedPath = nil
        interdiffDetail = nil
    }

    private func refreshInterdiff() {
        interdiffLoading = false
        interdiffError = nil
        fileLoading = false
        fileError = nil
        guard let repo, let from = selectedFromCommitId, let to = selectedToCommitId else {
            clearFiles()
            return
        }
        if from == to {
            clearFiles()
            interdiffDetail = entries.first { $0.commitId.id == to }
                .map { ChangeDetail(info: $0.asPlaceholderInfo(), diff: [], renamesPending: false) }
            return
        }
        interdiffLoading = true
        Task.detached { [weak self] in
            let result: (detail: ChangeDetail?, error: String?)
            do {
                result = try (repo.interdiffSummary(fromRev: from, toRev: to), nil)
            } catch {
                result = (nil, error.friendlyDescription)
            }
            await MainActor.run { [weak self] in
                guard let self,
                      selectedFromCommitId == from,
                      selectedToCommitId == to
                else { return }
                interdiffLoading = false
                interdiffDetail = result.detail
                interdiffError = result.error
                let shown = selectedPath ?? preferredPath
                let files = result.detail?.diff ?? []
                selectedPath = (files.first { $0.path == shown } ?? files.first)?.path
                loadFile(path: selectedPath)
            }
        }
    }

    func followFileSelection(_ path: String?, changed: Bool) {
        preferredPath = path
        if let path, interdiffDetail?.diff.contains(where: { $0.path == path }) == true {
            selectFile(path)
        } else if changed {
            // Only an explicit file selection leaves the comparison. Older versions may contain paths absent from the current change.
            selection = OrderedSelection(selected: [], primary: nil, anchor: nil)
            loadInterdiff()
        }
    }

    func selectFile(_ path: String) {
        guard selectedPath != path else { return }
        selectedPath = path
        loadFile(path: path)
    }

    func loadFile(path: String?) {
        if fileDiff?.hunk.path != path {
            fileDiff = nil
        }
        fileLoading = false
        fileError = nil
        guard let path, let repo,
              let from = selectedFromCommitId, let to = selectedToCommitId
        else { return }
        let source = interdiffDetail?.diff.first { $0.path == path }
            .flatMap { $0.hunkType.hasSource ? $0.oldPath : nil }
        fileLoading = true
        Task.detached { [weak self] in
            let result: (hunk: DiffHunk?, error: String?)
            do {
                let hunk = try source.map {
                    try repo.interdiffFileRenameWithMode(
                        fromRev: from, toRev: to, oldPath: $0, newPath: path, projectionMode: .processed
                    )
                } ?? repo.interdiffFile(fromRev: from, toRev: to, path: path)
                result = (hunk, nil)
            } catch {
                result = (nil, error.friendlyDescription)
            }
            await MainActor.run { [weak self] in
                guard let self,
                      selectedPath == path,
                      selectedFromCommitId == from,
                      selectedToCommitId == to
                else { return }
                fileLoading = false
                fileDiff = result.hunk.map { EvologFileDiff(from: from, to: to, hunk: $0) }
                fileError = result.error
            }
        }
    }

    func copyRestoreCommand(_ commitId: String, into rev: String) {
        copyToPasteboard("jj restore --from \(commitId) --into \(rev)")
    }

    func copyToPasteboard(_ value: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(value, forType: .string)
    }
}

extension EvologRow {
    var isCollapsedRun: Bool {
        count > 1
    }

    var range: Range<Int> {
        Int(start) ..< Int(start + count)
    }

    var actionIndex: Int {
        Int(start)
    }
}
