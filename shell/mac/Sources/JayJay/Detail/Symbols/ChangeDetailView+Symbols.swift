import JayJayCore
import JayJayDiffUI
import SwiftUI

extension ChangeDetailView {
    /// A jj server answers no lookups.
    var symbolAction: ((DiffSymbolClick, String) -> Void)? {
        repo?.isReadOnly() == false ? findSymbol : nil
    }

    private func findSymbol(_ click: DiffSymbolClick, in path: String) {
        guard let repo else { return }
        let commitId = detail.info.commitId.id
        let origin = (path: path, line: click.line, name: click.name, selection: fileSelection)
        let hidesReviewed = appSettings.hideReviewedFiles && showsReviewMarks
        symbolFinder.find(
            SymbolLookup(symbol: click.symbol, path: path, commitId: commitId, repo: repo),
            for: click,
            settings: appSettings,
            actions: .init(
                shownPaths: visibleDiff
                    .filter { !$0.isContentFreeRenameOrCopy && !(hidesReviewed && reviewedPaths.contains($0.path)) }
                    .map(\.path),
                onJump: { location in
                    if !shownHunks.contains(where: { $0.path == location.path }) {
                        selectFile(location.path)
                    }
                    symbolOrigins.append(SymbolOrigin(
                        commitId: commitId, path: origin.path, line: origin.line, name: origin.name,
                        selection: origin.selection, destination: fileSelection
                    ))
                    reveal(origin.name, line: .new(location.line), of: location.path, from: origin.path)
                },
                onOpenInEditor: !repoPath.isSSHLocation
                    ? { appSettings.openInEditor(filePath: $0.path, repoPath: repoPath, line: $0.line) }
                    : nil
            )
        )
    }

    private func returnToOrigin() {
        guard let origin = symbolOrigins.popLast() else { return }
        fileSelection = origin.selection.preserved(in: Set(visibleDiff.map(\.path)))
        reveal(origin.name, line: origin.line, of: origin.path)
    }

    private func reveal(_ name: String, line: DiffSourceLine, of path: String, from clickedPath: String? = nil) {
        collapsedFiles.remove(path)
        lineReveal = FileLineReveal(path: path, line: line, name: name, waitsForStack: isStacked && path != clickedPath)
    }

    /// A jump into a file too large for the stack opens it alone, which must not lose the way back.
    func showAlone(_ path: String) {
        let isJumpTarget = lineReveal?.path == path && symbolOrigins.last?.destination == fileSelection
        selectSingleFile(path)
        if isJumpTarget {
            symbolOrigins[symbolOrigins.count - 1].destination = fileSelection
        }
    }

    func clearSymbolNavigation() {
        symbolFinder.dismiss()
        symbolOrigins = []
        lineReveal = nil
    }

    /// Offered while the files the jump landed on are still the ones on show, in the commit it started from: a rewrite moves its lines.
    @ViewBuilder var symbolBackButton: some View {
        if let origin = symbolOrigins.last, origin.destination == fileSelection, origin.commitId == detail.info.commitId.id {
            Button(action: returnToOrigin) {
                Label(Localized.Diff.symbolBackTo(place: origin.place), systemImage: "chevron.backward")
                    .jayjayFont(11, weight: .medium)
                    .padding(.horizontal, 12)
                    .frame(height: 28)
                    .contentShape(Capsule())
            }
            .buttonStyle(.plain)
            .glassEffect(in: Capsule())
            .keyboardShortcut("[", modifiers: .command)
            .padding(.bottom, 14)
            .accessibilityIdentifier(AID.Diff.symbolBack)
        }
    }
}
