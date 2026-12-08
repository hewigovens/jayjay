import AppKit
import SwiftUI

/// SwiftUI focus cannot leave the Settings sidebar without Keyboard Navigation, so the grid takes arrow keys through an AppKit first responder.
struct ThemeGridFocus: NSViewRepresentable {
    let target: Target
    @Binding var isFocused: Bool
    let onMove: (MoveCommandDirection) -> Void

    final class Target {
        weak var view: NSView?

        func focus() {
            guard let view else { return }
            view.window?.makeFirstResponder(view)
        }
    }

    func makeNSView(context: Context) -> NSView {
        let view = KeyView()
        target.view = view
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {
        guard let view = view as? KeyView else { return }
        view.onMove = onMove
        view.onFocusChange = { focused in isFocused = focused }
    }

    private final class KeyView: NSView {
        var onMove: (MoveCommandDirection) -> Void = { _ in }
        var onFocusChange: (Bool) -> Void = { _ in }

        override var acceptsFirstResponder: Bool { true }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func becomeFirstResponder() -> Bool {
            onFocusChange(true)
            return true
        }

        override func resignFirstResponder() -> Bool {
            onFocusChange(false)
            return true
        }

        override func keyDown(with event: NSEvent) {
            switch event.specialKey {
                case .leftArrow?, .rightArrow?, .upArrow?, .downArrow?:
                    interpretKeyEvents([event])
                default:
                    super.keyDown(with: event)
            }
        }

        override func moveLeft(_ sender: Any?) { onMove(.left) }
        override func moveRight(_ sender: Any?) { onMove(.right) }
        override func moveUp(_ sender: Any?) { onMove(.up) }
        override func moveDown(_ sender: Any?) { onMove(.down) }
    }
}
