import AppKit

/// Holds one item of a lazy stack where it is on screen while the stack above it resizes: measuring one item makes the stack re-estimate the ones it has not shown, which moves everything below by more than any single item reports.
@MainActor
final class ScrollPlaceKeeper {
    nonisolated static let contentSpace = "ScrollPlaceKeeper.content"
    private static let quietInterval: TimeInterval = 1

    private weak var scrollView: NSScrollView?
    private var observer: NSObjectProtocol?
    private var heldID: String?
    private var pending: CGFloat = 0
    private var quietDeadline = Date.distantPast

    deinit {
        observer.map(NotificationCenter.default.removeObserver)
    }

    /// Keeps the item where it is until the stack has left it alone for a moment.
    func hold(_ id: String, in scrollView: NSScrollView?) {
        observe(scrollView)
        heldID = id
        pending = 0
        quietDeadline = Date().addingTimeInterval(Self.quietInterval)
    }

    func moved(_ id: String, by delta: CGFloat) {
        guard id == heldID, delta != 0 else { return }
        guard Date() < quietDeadline else {
            heldID = nil
            return
        }
        quietDeadline = Date().addingTimeInterval(Self.quietInterval)
        pending += delta
        applyPending()
    }

    private func observe(_ scrollView: NSScrollView?) {
        guard scrollView !== self.scrollView else { return }
        observer.map(NotificationCenter.default.removeObserver)
        observer = nil
        self.scrollView = scrollView
        guard let document = scrollView?.documentView else { return }
        document.postsFrameChangedNotifications = true
        // Delivered in place, not queued: the position has to follow a resize before the resize is drawn.
        observer = NotificationCenter.default.addObserver(forName: NSView.frameDidChangeNotification, object: document, queue: nil) { [weak self] _ in
            MainActor.assumeIsolated { self?.applyPending() }
        }
    }

    /// The document may take its new height only after the layout pass that moved the item, and until then a scroll past its old end is clamped away.
    private func applyPending() {
        guard pending != 0, let scrollView, let document = scrollView.documentView else { return }
        let clip = scrollView.contentView
        let y = clip.bounds.minY + pending
        guard y <= document.frame.maxY - clip.bounds.height + 0.5 else { return }
        pending = 0
        clip.scroll(to: NSPoint(x: clip.bounds.minX, y: max(y, 0)))
        scrollView.reflectScrolledClipView(clip)
    }
}
