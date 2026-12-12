import AppKit
import JayJayCore
import SwiftUI

struct ImageDiffDivider: View {
    static let width: CGFloat = 12

    @Binding var fraction: CGFloat
    let availableWidth: CGFloat

    var overlay = false

    private static let step: CGFloat = 0.05

    private var position: Binding<CGFloat> {
        let range: ClosedRange<CGFloat> = overlay ? 0 ... 1 : 0.1 ... 0.9
        return Binding(get: { fraction }, set: { fraction = min(range.upperBound, max(range.lowerBound, $0)) })
    }

    var body: some View {
        MouseHandler(fraction: position, availableWidth: availableWidth)
            .frame(width: Self.width)
            .overlay {
                Rectangle()
                    .fill(overlay ? Color.accentColor : Color.primary.opacity(0.15))
                    .frame(width: overlay ? 2 : 1)
                    .allowsHitTesting(false)
            }
            .focusable()
            .onKeyPress(.leftArrow) {
                position.wrappedValue -= Self.step
                return .handled
            }
            .onKeyPress(.rightArrow) {
                position.wrappedValue += Self.step
                return .handled
            }
            .help(overlay ? Localized.Diff.imageComparisonDivider : Localized.Diff.dragToResizeImagesDoubleClick)
            .accessibilityElement()
            .accessibilityLabel(Localized.Diff.imageComparisonDivider)
            .accessibilityValue(Localized.Diff.beforePercent(percent: Int((fraction * 100).rounded())))
            .accessibilityAdjustableAction { direction in
                switch direction {
                    case .increment: position.wrappedValue += Self.step
                    case .decrement: position.wrappedValue -= Self.step
                    @unknown default: break
                }
            }
            .accessibilityAction(named: Localized.Diff.restoreEqualWidths) { fraction = 0.5 }
    }

    private struct MouseHandler: NSViewRepresentable {
        @Binding var fraction: CGFloat
        let availableWidth: CGFloat

        func makeNSView(context: Context) -> MouseView {
            MouseView()
        }

        func updateNSView(_ view: MouseView, context: Context) {
            view.fraction = $fraction
            view.availableWidth = availableWidth
        }
    }

    final class MouseView: NSView {
        var fraction: Binding<CGFloat> = .constant(0.5)
        var availableWidth: CGFloat = 0
        private var dragStart: (position: NSPoint, fraction: CGFloat)?
        private var didDrag = false

        override func acceptsFirstMouse(for event: NSEvent?) -> Bool {
            true
        }

        override func resetCursorRects() {
            addCursorRect(bounds, cursor: .resizeLeftRight)
        }

        override func mouseDown(with event: NSEvent) {
            dragStart = (event.locationInWindow, fraction.wrappedValue)
            didDrag = false
        }

        override func mouseDragged(with event: NSEvent) {
            guard let dragStart, availableWidth > 0 else { return }
            let dx = event.locationInWindow.x - dragStart.position.x
            let dy = event.locationInWindow.y - dragStart.position.y
            didDrag = didDrag || hypot(dx, dy) > 1
            fraction.wrappedValue = dragStart.fraction + dx / availableWidth
        }

        override func mouseUp(with event: NSEvent) {
            defer { dragStart = nil }
            guard let dragStart, event.clickCount == 2, !didDrag else { return }
            let dx = event.locationInWindow.x - dragStart.position.x
            let dy = event.locationInWindow.y - dragStart.position.y
            if hypot(dx, dy) <= 1 {
                fraction.wrappedValue = 0.5
            }
        }
    }
}
