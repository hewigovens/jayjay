import AppKit

/// Draws the image fitted to the pane, never upscaled, so magnification starts from the same view the pane showed before.
final class ZoomableImageCanvas: NSView {
    static let inset: CGFloat = 8

    var comparison: ImageComparison? {
        didSet { needsDisplay = true }
    }

    var image: NSImage? {
        didSet { needsDisplay = true }
    }

    override init(frame: NSRect) {
        super.init(frame: frame)
        setAccessibilityElement(true)
        setAccessibilityRole(.image)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool {
        true
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let image, image.size.width > 0, image.size.height > 0 else { return }
        let area = bounds.insetBy(dx: Self.inset, dy: Self.inset)
        if let comparison {
            // The handle spans the full scroll view, including space reserved for scrollbars.
            let viewport = enclosingScrollView.map { convert($0.bounds, from: $0) } ?? visibleRect
            comparison.draw(before: image, in: area, visible: viewport, magnification: enclosingScrollView?.magnification ?? 1)
            return
        }
        let scale = min(1, area.width / image.size.width, area.height / image.size.height)
        let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
        let rect = CGRect(x: area.midX - size.width / 2, y: area.midY - size.height / 2, width: size.width, height: size.height)
        NSGraphicsContext.current?.imageInterpolation = .high
        image.draw(in: rect)
    }

    override func mouseDown(with event: NSEvent) {
        guard event.clickCount == 2, let scrollView = enclosingScrollView else {
            super.mouseDown(with: event)
            return
        }
        if scrollView.magnification > scrollView.minMagnification {
            scrollView.animator().magnification = scrollView.minMagnification
        } else {
            scrollView.setMagnification(2, centeredAt: convert(event.locationInWindow, from: nil))
        }
    }
}
