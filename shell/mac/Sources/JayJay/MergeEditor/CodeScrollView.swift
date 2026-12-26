import AppKit

final class CodeScrollView: NSScrollView {
    private var onceSized: (() -> Void)?

    /// Runs `action` after a layout that gives the view a size, which SwiftUI may do well after filling in the text.
    func whenSized(_ action: @escaping () -> Void) {
        onceSized = action
        needsLayout = true
    }

    override func layout() {
        super.layout()
        guard !bounds.isEmpty, let action = onceSized else { return }
        onceSized = nil
        DispatchQueue.main.async(execute: action)
    }
}
