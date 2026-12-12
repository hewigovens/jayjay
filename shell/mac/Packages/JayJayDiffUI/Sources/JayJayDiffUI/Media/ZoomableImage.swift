import AppKit
import SwiftUI

/// Pinch, smart zoom, or double-click to magnify an image, then scroll to pan, the way HTML previews zoom through WKWebView.
struct ZoomableImage: NSViewRepresentable {
    let image: NSImage
    let accessibilityLabel: String
    var sync: ImageZoomSync?
    var comparison: ImageComparison?

    func makeNSView(context: Context) -> ZoomableImageScrollView {
        ZoomableImageScrollView()
    }

    func updateNSView(_ view: ZoomableImageScrollView, context: Context) {
        view.show(image, accessibilityLabel: accessibilityLabel)
        view.comparison = comparison
        view.sync = sync
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: ZoomableImageScrollView, context: Context) -> CGSize? {
        let inset = ZoomableImageCanvas.inset * 2
        let natural = CGSize(width: image.size.width + inset, height: image.size.height + inset)
        let width = proposal.width ?? natural.width
        let height = proposal.height ?? natural.height * min(1, width / max(natural.width, 1))
        return CGSize(width: width, height: height)
    }
}
