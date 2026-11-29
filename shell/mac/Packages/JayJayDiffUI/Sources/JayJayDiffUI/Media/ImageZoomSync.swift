import AppKit

/// Keeps the Before and After panes of an image diff on the same zoom and region.
final class ImageZoomSync {
    let panes = NSHashTable<ZoomableImageScrollView>.weakObjects()
    private var isSyncing = false

    func paneDidMove(_ source: ZoomableImageScrollView) {
        guard !isSyncing else { return }
        isSyncing = true
        defer { isSyncing = false }
        for pane in panes.allObjects where pane !== source {
            pane.follow(magnification: source.magnification, center: source.visibleCenter)
        }
    }
}
