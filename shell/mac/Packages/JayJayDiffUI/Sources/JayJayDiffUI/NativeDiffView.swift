import AppKit
import JayJayCore
import SwiftUI

public struct NativeDiffView: NSViewRepresentable {
    public typealias Coordinator = NativeDiffContextCoordinator

    public let diff: FileDiff
    let stackedCache: StackedDiffViewCache?
    public var gutterActions: (any DiffGutterContextActions)?
    /// Passed as a property (not pulled through `gutterActions`) so SwiftUI re-runs `updateNSView` when the note list changes.
    public var reviewNotes: [DiffReviewNoteSummary]
    /// Precomputed once per loaded diff by the owner; `updateNSView` re-runs on every observed change and the display-line/group FFI is O(diff bytes).
    public var displayLines: [DiffLine]?
    public var displayGroups: [ChangeGroup]?
    public var reserveNoteColumn: Bool
    public var compactGutterWidth: Bool
    /// Shows a dedicated +/- column for compact merge-hunk comparisons where the change type must never be confused with editable text.
    public var showsChangeMarkers: Bool
    public var onExpandContext: ((ContextExpansionRequest) -> Void)?
    public var resetSelectionGeneration: UInt64
    /// Enables constant-time selection refreshes when the owner increments this value for every rendered-content change.
    public var contentGeneration: UInt64?
    /// Passed as a property so SwiftUI re-runs `updateNSView` when hunk/file review marks change.
    public var reviewStateGeneration: UInt64
    public var revealFeedback: ContextExpansionReveal?
    /// When set, the view sizes to its full content: inner scrolling is disabled and every laid-out height change is reported so the host can match its frame.
    public var onContentHeightChanged: ((CGFloat) -> Void)?
    public var onFindSymbol: ((DiffSymbolClick) -> Void)?
    public var lineReveal: DiffLineReveal?

    @Environment(\.colorScheme) var colorScheme
    @Environment(\.diffPalettes) var diffPalettes
    @Environment(\.diffTypography) var typography
    @Environment(\.accessibilityReduceMotion) var reduceMotion

    public init(
        diff: FileDiff,
        stackedCache: StackedDiffViewCache? = nil,
        gutterActions: (any DiffGutterContextActions)? = nil,
        reviewNotes: [DiffReviewNoteSummary] = [],
        displayLines: [DiffLine]? = nil,
        displayGroups: [ChangeGroup]? = nil,
        reserveNoteColumn: Bool = false,
        compactGutterWidth: Bool = false,
        showsChangeMarkers: Bool = false,
        onExpandContext: ((ContextExpansionRequest) -> Void)? = nil,
        resetSelectionGeneration: UInt64 = 0,
        contentGeneration: UInt64? = nil,
        reviewStateGeneration: UInt64 = 0,
        revealFeedback: ContextExpansionReveal? = nil,
        onContentHeightChanged: ((CGFloat) -> Void)? = nil,
        onFindSymbol: ((DiffSymbolClick) -> Void)? = nil,
        lineReveal: DiffLineReveal? = nil
    ) {
        self.diff = diff
        self.stackedCache = stackedCache
        self.gutterActions = gutterActions
        self.reviewNotes = reviewNotes
        self.displayLines = displayLines
        self.displayGroups = displayGroups
        self.reserveNoteColumn = reserveNoteColumn
        self.compactGutterWidth = compactGutterWidth
        self.showsChangeMarkers = showsChangeMarkers
        self.onExpandContext = onExpandContext
        self.resetSelectionGeneration = resetSelectionGeneration
        self.contentGeneration = contentGeneration
        self.reviewStateGeneration = reviewStateGeneration
        self.revealFeedback = revealFeedback
        self.onContentHeightChanged = onContentHeightChanged
        self.onFindSymbol = onFindSymbol
        self.lineReveal = lineReveal
    }
}
