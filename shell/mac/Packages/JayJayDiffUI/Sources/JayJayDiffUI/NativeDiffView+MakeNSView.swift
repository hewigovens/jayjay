import AppKit
import SwiftUI

public extension NativeDiffView {
    func makeCoordinator() -> NativeDiffContextCoordinator {
        NativeDiffContextCoordinator()
    }

    func makeNSView(context: Context) -> DiffTextContainerView {
        if let stackedCache, let displayLines {
            let coordinator = context.coordinator
            coordinator.stackedCache = stackedCache
            coordinator.stackedPath = diff.path
            if let entry = stackedCache.take(diff.path), entry.render.lines == displayLines {
                coordinator.stackedRender = entry.render
                coordinator.stackedGutter = entry.gutter
                entry.view.textView.delegate = coordinator
                return entry.view
            }
        }
        let gutterContainer = NSTextContainer(
            containerSize: NSSize(width: 0, height: CGFloat.greatestFiniteMagnitude)
        )
        gutterContainer.widthTracksTextView = true
        gutterContainer.lineFragmentPadding = 0

        let gutterScrollView = DiffScrollView()
        gutterScrollView.hasVerticalScroller = false
        gutterScrollView.hasHorizontalScroller = false
        gutterScrollView.autohidesScrollers = true
        gutterScrollView.drawsBackground = false

        let gutterTextView = gutterContainer.makeTextKit1View(DiffLayoutManager()) {
            DiffGutterTextView(frame: gutterScrollView.bounds, textContainer: $0)
        }
        gutterTextView.isEditable = false
        gutterTextView.isSelectable = true
        // The layout manager draws its own inset highlight; the system styling would also recolor the ✓/● marker glyphs to selectedTextColor.
        gutterTextView.selectedTextAttributes = [:]
        gutterTextView.isVerticallyResizable = true
        gutterTextView.isHorizontallyResizable = false
        gutterTextView.autoresizingMask = [.width]
        gutterTextView.textContainerInset = NSSize(width: 8, height: 0)
        gutterTextView.drawsBackground = false
        gutterTextView.identifier = NSUserInterfaceItemIdentifier("diff.gutter")
        gutterTextView.setAccessibilityIdentifier("diff.gutter")
        gutterTextView.minSize = NSSize(width: 0, height: 0)
        gutterTextView.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        gutterScrollView.documentView = gutterTextView

        let scrollView = DiffScrollView()
        scrollView.hasVerticalScroller = true
        scrollView.hasHorizontalScroller = false
        scrollView.autohidesScrollers = true
        scrollView.drawsBackground = false

        let textContainer = DiffTextContainer(containerSize: NSSize(
            width: 0,
            height: CGFloat.greatestFiniteMagnitude
        ))
        textContainer.widthTracksTextView = true
        textContainer.lineFragmentPadding = 4
        textContainer.lineBreakMode = .byWordWrapping

        let textView = textContainer.makeTextKit1View(DiffLayoutManager()) {
            DiffTextView(frame: scrollView.bounds, textContainer: $0)
        }
        textView.isEditable = false
        textView.isSelectable = true
        textView.autoresizingMask = [.width]
        textView.isVerticallyResizable = true
        textView.isHorizontallyResizable = false
        textView.textContainerInset = NSSize(width: 4, height: 0)
        textView.drawsBackground = false
        textView.usesFindBar = true
        textView.isIncrementalSearchingEnabled = true
        textView.identifier = NSUserInterfaceItemIdentifier("diffTextView")
        textView.setAccessibilityIdentifier("diff.text")
        textView.minSize = NSSize(width: 0, height: 0)
        textView.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        textView.delegate = context.coordinator

        scrollView.documentView = textView
        return DiffTextContainerView(
            gutterScrollView: gutterScrollView,
            gutterTextView: gutterTextView,
            scrollView: scrollView,
            textView: textView
        )
    }
}
