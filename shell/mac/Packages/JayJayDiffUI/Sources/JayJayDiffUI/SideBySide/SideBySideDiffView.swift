import AppKit
import JayJayCore
import SwiftUI

/// GitHub Desktop-style two-column diff: left = old, right = new, synced scroll.
public struct SideBySideDiffView: View {
    public let diff: FileDiff
    public var onExpandContext: ((ContextExpansionRequest) -> Void)?
    public var resetSelectionGeneration: UInt64
    public var revealFeedback: ContextExpansionReveal?
    public var onContentHeightChanged: ((CGFloat) -> Void)?
    public var onFindSymbol: ((DiffSymbolClick) -> Void)?
    public var lineReveal: DiffLineReveal?

    public init(
        diff: FileDiff,
        onExpandContext: ((ContextExpansionRequest) -> Void)? = nil,
        resetSelectionGeneration: UInt64 = 0,
        revealFeedback: ContextExpansionReveal? = nil,
        onContentHeightChanged: ((CGFloat) -> Void)? = nil,
        onFindSymbol: ((DiffSymbolClick) -> Void)? = nil,
        lineReveal: DiffLineReveal? = nil
    ) {
        self.diff = diff
        self.onExpandContext = onExpandContext
        self.resetSelectionGeneration = resetSelectionGeneration
        self.revealFeedback = revealFeedback
        self.onContentHeightChanged = onContentHeightChanged
        self.onFindSymbol = onFindSymbol
        self.lineReveal = lineReveal
    }

    public var body: some View {
        SideBySideRepresentable(
            diff: diff,
            onExpandContext: onExpandContext,
            resetSelectionGeneration: resetSelectionGeneration,
            revealFeedback: revealFeedback,
            onContentHeightChanged: onContentHeightChanged,
            onFindSymbol: onFindSymbol,
            lineReveal: lineReveal
        )
    }
}
