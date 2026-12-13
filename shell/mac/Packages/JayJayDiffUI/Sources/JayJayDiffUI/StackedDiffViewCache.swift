import AppKit

/// A small per-stack pool of detached TextKit layouts for the return trip.
@MainActor
public final class StackedDiffViewCache {
    struct Entry {
        let path: String
        let view: DiffTextContainerView
        let render: NativeDiffContextCoordinator.StackedRender
        let gutter: NativeDiffGutterRenderContext
    }

    private var entries: [Entry] = []

    public init() {}

    func take(_ path: String) -> Entry? {
        guard let index = entries.firstIndex(where: { $0.path == path }) else { return nil }
        let entry = entries.remove(at: index)
        guard entry.view.superview == nil, entry.view.window == nil else { return nil }
        return entry
    }

    fileprivate func store(_ entry: Entry) {
        entries.removeAll { $0.path == entry.path }
        entries.append(entry)
        if entries.count > 16 { entries.removeFirst() }
    }
}

public extension NativeDiffView {
    static func dismantleNSView(_ view: DiffTextContainerView, coordinator: Coordinator) {
        guard let cache = coordinator.stackedCache, let path = coordinator.stackedPath,
              let render = coordinator.stackedRender, let gutter = coordinator.stackedGutter,
              let text = view.textView as? DiffTextView, render.selection == nil,
              render.lines.count <= 400, (text.textStorage?.length ?? 0) <= 32768,
              !view.scrollView.isFindBarVisible, !view.gutterTextView.isDraggingLineSelection,
              text.selectedRange().length == 0, view.gutterTextView.selectedRange().length == 0,
              !text.showsFindHighlights, view.gutterTextView.activeNotePopover == nil
        else { return }

        // Drop actions and closures that retain the old SwiftUI card before parking its layout.
        view.onContentHeightChanged = nil
        view.onContentLayoutChanged = nil
        view.textView.delegate = nil
        view.gutterTextView.clearStackedInteractions()
        view.clearLinkHover()
        view.lastRevealFeedbackGeneration = nil
        view.pendingRevealFeedback = nil
        view.pendingViewportAnchor = nil
        cache.store(.init(path: path, view: view, render: render, gutter: gutter))
    }
}
