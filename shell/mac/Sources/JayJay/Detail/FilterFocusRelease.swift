import SwiftUI

/// Takes typing away from a file filter or find field in its own window as it appears over them.
struct FilterFocusRelease: NSViewRepresentable {
    func makeNSView(context _: Context) -> ReleaseView {
        ReleaseView()
    }

    func updateNSView(_: ReleaseView, context _: Context) {}

    final class ReleaseView: NSView {
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window, window.isEditingFilterOrFind {
                window.makeFirstResponder(nil)
            }
        }

        override func hitTest(_: NSPoint) -> NSView? {
            nil
        }
    }
}
