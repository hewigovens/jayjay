import Foundation
import JayJayCore
import JayJayDiffUI

extension DiffSection {
    struct LineRevealBasis: Equatable {
        let id: UUID?
        let diffBasis: String?
        let lineCount: Int?
    }

    var symbolAction: ((DiffSymbolClick) -> Void)? {
        supportsSymbolSearch(path: hunk.path) ? onFindSymbol : nil
    }

    var lineRevealBasis: LineRevealBasis {
        LineRevealBasis(id: lineReveal?.id, diffBasis: loadedDiff?.basis, lineCount: fileDiff?.lines.count)
    }

    var visibleLineReveal: DiffLineReveal? {
        guard let lineReveal, let onLineRevealed, showsLine(lineReveal.line) else { return nil }
        return DiffLineReveal(id: lineReveal.id, line: lineReveal.line, name: lineReveal.name, onRevealed: onLineRevealed)
    }

    private func showsLine(_ line: DiffSourceLine) -> Bool {
        fileDiff?.lines.contains {
            switch line {
                case let .old(number): $0.style == .removed && $0.oldLineNo == number
                case let .new(number): $0.newLineNo == number
            }
        } == true
    }

    /// Unfolds what hides the requested line, or gives up on a line the diff cannot show.
    func showRevealedLine() {
        guard let lineReveal, hasCurrentRenderableDiff, let lines = fileDiff?.lines else { return }
        if foldsLargeDiff {
            onShowAlone?()
        } else if !showsLine(lineReveal.line) {
            let region = lineReveal.line.newLine.flatMap { line in
                lines.lazy.compactMap(\.contextRegion).first {
                    $0.newStartLine <= line && line - $0.newStartLine < $0.lineCount
                }
            }
            if let region {
                expandContext(.region(regionId: region.id, expansion: .showAll))
            } else {
                onLineRevealed?()
            }
        }
    }
}
