import AppKit
import SwiftUI

/// Applies a one-off configuration to the hosting window (tagging identity, representedURL, ...) once the content is in it.
struct WindowConfigurator: NSViewRepresentable {
    let configure: (NSWindow) -> Void

    func makeNSView(context: Context) -> NSView {
        let view = WindowAttachmentView()
        view.onAttach = { window in
            // Content can attach in the middle of a view update, where SwiftUI drops state changes.
            DispatchQueue.main.async { configure(window) }
        }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {}
}
