import Foundation

/// Maps a jj operation description to an SF Symbol. Shared by the Operation Log, the status bar's last-operation item, and the evolog so the same operation reads the same everywhere.
enum OperationIcon {
    private struct Entry {
        let keywords: [String]
        let symbol: String
    }

    /// Keyword → icon, in priority order. Specific verbs come before the generic "commit" fallback, since most descriptions contain "commit" (e.g. "rebase commit X"). First entry with a matching keyword wins.
    private static let table: [Entry] = [
        Entry(keywords: ["snapshot"], symbol: "camera"),
        Entry(keywords: ["bookmark"], symbol: "bookmark"),
        Entry(keywords: ["rebase", "parallelize"], symbol: "arrow.triangle.branch"),
        Entry(keywords: ["abandon"], symbol: "trash"),
        Entry(keywords: ["squash", "absorb"], symbol: "arrow.down.to.line"),
        Entry(keywords: ["describe"], symbol: "text.bubble"),
        Entry(keywords: ["duplicate"], symbol: "plus.square.on.square"),
        Entry(keywords: ["split"], symbol: "scissors"),
        Entry(keywords: ["check out", "edit"], symbol: "pencil.circle"),
        Entry(keywords: ["new "], symbol: "plus.circle"),
        Entry(keywords: ["restore", "undo"], symbol: "arrow.uturn.backward"),
        Entry(keywords: ["merge"], symbol: "arrow.triangle.merge"),
        Entry(keywords: ["fetch"], symbol: "arrow.down.circle"),
        Entry(keywords: ["push"], symbol: "arrow.up.circle"),
        Entry(keywords: ["import", "export"], symbol: "arrow.left.arrow.right"),
        Entry(
            keywords: ["reconcile", "concurrent"],
            symbol: "arrow.triangle.2.circlepath"
        ),
        Entry(keywords: ["commit"], symbol: "checkmark.circle")
    ]

    static func symbol(for description: String) -> String {
        let text = description.lowercased()
        return table.first { entry in
            entry.keywords.contains { text.contains($0) }
        }?.symbol ?? "clock.arrow.circlepath"
    }
}
