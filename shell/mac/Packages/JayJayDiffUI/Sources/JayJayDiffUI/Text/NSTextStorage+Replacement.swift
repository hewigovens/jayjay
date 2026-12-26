import AppKit

extension NSTextStorage {
    func replaceContents(with text: NSAttributedString) {
        // Clear existing attribute runs first to avoid costly run-array shifts during full replacement.
        beginEditing()
        deleteCharacters(in: NSRange(location: 0, length: length))
        append(text)
        endEditing()
    }
}

extension NSTextView {
    /// Keeps the selection when only the styling changes, since a diff redraws whenever its window gains or loses focus.
    func replaceContents(with text: NSAttributedString) {
        // Comparing the text of a large diff takes milliseconds, so only a selection worth keeping pays for it.
        let hasSelection = NSMaxRange(selectedRange()) > 0
        let selection = hasSelection && string == text.string ? selectedRanges : nil
        (self as? DiffTextView)?.finder?.noteClientStringWillChange()
        textStorage?.replaceContents(with: text)
        if let selection {
            selectedRanges = selection
        }
    }
}
