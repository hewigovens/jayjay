import JayJayCore
import JayJayDiffUI
import SwiftUI

extension DiffSection: DiffGutterEditActions {
    var currentSelectedLineRange: ClosedRange<Int>? {
        selectedLineRange
    }

    var canOpenDiffEdit: Bool {
        onOpenDiffEdit != nil && hunk.projection == nil
    }

    var canAbandonSelectedLines: Bool {
        guard isWorkingCopy, hunk.projection == nil, !hunk.hunkType.hasSource, let fileDiff else { return false }
        // Conflicts materialize as marker text the core partitioner would treat as literal content; the core guard rejects them, so hide the action like the GPUI shell instead of offering an error.
        return !fileDiff.lines.contains { $0.conflictKind != .none }
    }

    var canEditFile: Bool {
        onEditFile != nil && hasCurrentRenderableDiff && loadedDiff?.content.supportsFileEditor == true
    }

    var externalEditorName: String? {
        onOpenInExternalEditor != nil && settings.externalEditorOpensAtLine ? settings.externalEditor.title : nil
    }

    func editFile(atLine line: UInt32) {
        onEditFile?(line)
    }

    func openInExternalEditor(atLine line: UInt32) {
        onOpenInExternalEditor?(line)
    }

    func didSelectLines(_ lineRange: ClosedRange<Int>) {
        selectedLineRange = lineRange
    }

    func openDiffEdit() {
        onOpenDiffEdit?()
    }

    func abandonSelectedLines(in lineRange: ClosedRange<Int>) {
        guard let actions,
              let repo,
              let rev,
              let fileDiff
        else { return }

        let oldContent = loadedOldContent ?? hunk.oldContent
        let newContent = loadedNewContent ?? hunk.newContent
        let selectedKeys = Self.changedLineKeys(
            in: loadedDisplayLines ?? diffDisplayLines(lines: fileDiff.lines),
            lineRange: lineRange
        )
        guard !selectedKeys.isEmpty else { return }

        let path = hunk.path
        let oldPath = hunk.oldPath
        let hunkType = hunk.hunkType
        let ignoreWhitespace = settings.ignoreWhitespace
        Task.detached { [repo] in
            let fullDiff = repo.computeNativeDiffFull(
                path: path,
                oldContent: oldContent ?? "",
                newContent: newContent ?? "",
                ignoreWhitespace: ignoreWhitespace
            )
            let fullLineIndices = fullDiff.lines.enumerated().compactMap { index, line in
                selectedKeys.contains(diffEditLineKey(line)) ? index + 1 : nil
            }
            let spans = diffEditCollapsedSpans(fullLineIndices)
            guard !spans.isEmpty else { return }

            await MainActor.run {
                actions.applyDiffSelection(
                    rev: rev,
                    destination: .removeFromSource,
                    selections: [
                        DiffEditFileSelection(
                            path: path,
                            oldPath: oldPath,
                            oldContent: oldContent,
                            newContent: newContent,
                            hunkType: hunkType,
                            lineSpans: spans
                        )
                    ],
                    message: "",
                    ignoreWhitespace: ignoreWhitespace
                )
            }
        }
    }
}

extension DiffSection {
    /// The gutter numbers display rows, which order a changed block differently from `FileDiff.lines`.
    nonisolated static func changedLineKeys(in displayLines: [DiffLine], lineRange: ClosedRange<Int>) -> Set<String> {
        Set(displayLines.enumerated().compactMap { index, line in
            guard lineRange.contains(index + 1), line.style == .added || line.style == .removed else { return nil }
            return diffEditLineKey(line)
        })
    }
}

private func diffEditLineKey(_ line: DiffLine) -> String {
    let style = switch line.style {
        case .added: "added"
        case .removed: "removed"
        case .context: "context"
        case .separator: "separator"
        case .unchanged: "unchanged"
    }
    return "\(style)|\(line.oldLineNumber.map(String.init) ?? "-")|\(line.newLineNumber.map(String.init) ?? "-")"
}

private func diffEditCollapsedSpans(_ indices: [Int]) -> [DiffEditSpan] {
    guard let first = indices.first else { return [] }

    var spans: [DiffEditSpan] = []
    var start = first
    var previous = first

    for index in indices.dropFirst() {
        if index == previous + 1 {
            previous = index
            continue
        }
        spans.append(DiffEditSpan(lines: LineSpan(start: UInt32(start), count: UInt32(previous - start + 1))))
        start = index
        previous = index
    }

    spans.append(DiffEditSpan(lines: LineSpan(start: UInt32(start), count: UInt32(previous - start + 1))))
    return spans
}
