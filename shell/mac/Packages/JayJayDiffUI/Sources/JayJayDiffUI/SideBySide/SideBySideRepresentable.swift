import AppKit
import JayJayCore
import SwiftUI

public struct SideBySideRepresentable: NSViewRepresentable {
    public typealias Coordinator = SideBySideCoordinator

    public let diff: FileDiff
    public var onExpandContext: ((ContextExpansionRequest) -> Void)?
    public var resetSelectionGeneration: UInt64
    public var revealFeedback: ContextExpansionReveal?
    public var onContentHeightChanged: ((CGFloat) -> Void)?
    public var onFindSymbol: ((DiffSymbolClick) -> Void)?
    public var lineReveal: DiffLineReveal?

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.diffPalettes) private var diffPalettes
    @Environment(\.diffTypography) private var typography
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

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

    public func makeCoordinator() -> SideBySideCoordinator {
        SideBySideCoordinator()
    }

    public func makeNSView(context: Context) -> NSSplitView {
        let split = NSSplitView()
        split.isVertical = true
        split.dividerStyle = .thin
        split.delegate = context.coordinator

        let left = makeContainer()
        let right = makeContainer()
        (left.textView as? DiffTextView)?.findPartner = right.textView as? DiffTextView
        (right.textView as? DiffTextView)?.findPartner = left.textView as? DiffTextView
        left.textView.delegate = context.coordinator
        right.textView.delegate = context.coordinator
        // We pre-wrap rows in Rust via `wrapSbsRows` so each visual row is shorter
        // than the pane's column count. The NSTextContainer therefore should NOT
        // wrap on its own — that would re-wrap the pre-wrapped row and desync the panes.
        left.wrapsText = false
        right.wrapsText = false
        split.addSubview(left)
        split.addSubview(right)

        context.coordinator.leftContainer = left
        context.coordinator.rightContainer = right
        context.coordinator.startObserving()

        return split
    }

    public func updateNSView(_ split: NSSplitView, context: Context) {
        let font = typography.font
        let theme = diffPalettes.colors(for: colorScheme)
        context.coordinator.diff = diff
        context.coordinator.font = font
        context.coordinator.interfaceFont = typography.interfaceFont
        context.coordinator.lineSpacing = typography.lineSpacing
        context.coordinator.theme = theme
        context.coordinator.onExpandContext = onExpandContext
        context.coordinator.revealFeedback = revealFeedback
        context.coordinator.reduceMotion = reduceMotion
        context.coordinator.applySelectionResetGeneration(resetSelectionGeneration)
        for container in [context.coordinator.leftContainer, context.coordinator.rightContainer] {
            container?.setFitsContent(onContentHeightChanged != nil)
            container?.onFindSymbol = onFindSymbol
        }
        context.coordinator.leftContainer?.onContentHeightChanged = onContentHeightChanged
        context.coordinator.renderIfNeeded()
        let revealContainer = lineReveal?.line.newLine == nil ? context.coordinator.leftContainer : context.coordinator.rightContainer
        revealContainer?.scheduleLineReveal(lineReveal)
    }
}
