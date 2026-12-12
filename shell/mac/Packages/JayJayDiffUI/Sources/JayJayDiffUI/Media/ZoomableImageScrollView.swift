import AppKit

final class ZoomableImageScrollView: NSScrollView {
    private let canvas = ZoomableImageCanvas()

    var comparison: ImageComparison? {
        get { canvas.comparison }
        set { canvas.comparison = newValue }
    }

    weak var sync: ImageZoomSync? {
        didSet {
            guard sync !== oldValue else { return }
            oldValue?.panes.remove(self)
            sync?.panes.add(self)
        }
    }

    init() {
        super.init(frame: .zero)
        drawsBackground = false
        contentView.drawsBackground = false
        hasVerticalScroller = true
        hasHorizontalScroller = true
        autohidesScrollers = true
        allowsMagnification = true
        minMagnification = 1
        maxMagnification = 16
        documentView = canvas
        contentView.postsBoundsChangedNotifications = true
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(visibleRegionDidChange),
            name: NSView.boundsDidChangeNotification,
            object: contentView
        )
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    func show(_ image: NSImage, accessibilityLabel: String) {
        canvas.setAccessibilityLabel(accessibilityLabel)
        guard canvas.image !== image else { return }
        canvas.image = image
        magnification = minMagnification
    }

    override func tile() {
        super.tile()
        if canvas.frame.size != contentView.frame.size {
            canvas.setFrameSize(contentView.frame.size)
        }
    }

    /// Unzoomed, wheel scrolling belongs to the enclosing diff list.
    override func scrollWheel(with event: NSEvent) {
        if magnification > minMagnification {
            super.scrollWheel(with: event)
        } else {
            nextResponder?.scrollWheel(with: event)
        }
    }

    @objc private func visibleRegionDidChange() {
        if comparison != nil { canvas.needsDisplay = true }
        sync?.paneDidMove(self)
    }

    /// The visible center as a fraction of the canvas, so panes of different widths line up on the same spot.
    var visibleCenter: CGPoint {
        let visible = contentView.bounds
        let size = canvas.bounds.size
        guard size.width > 0, size.height > 0 else { return CGPoint(x: 0.5, y: 0.5) }
        return CGPoint(x: visible.midX / size.width, y: visible.midY / size.height)
    }

    func follow(magnification newMagnification: CGFloat, center: CGPoint) {
        magnification = newMagnification
        let size = canvas.bounds.size
        var visible = contentView.bounds
        visible.origin = CGPoint(x: center.x * size.width - visible.width / 2, y: center.y * size.height - visible.height / 2)
        contentView.scroll(to: contentView.constrainBoundsRect(visible).origin)
        reflectScrolledClipView(contentView)
    }
}
