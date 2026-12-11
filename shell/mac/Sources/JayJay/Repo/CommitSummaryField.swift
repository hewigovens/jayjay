import AppKit
import JayJayCore
import SwiftUI

/// Owns a TextKit 1 editor: the window's shared TextKit 2 field editor is sized narrower than an overflowing line, which hides the caret at its end.
struct CommitSummaryField: NSViewRepresentable {
    @Binding var text: String
    let font: NSFont
    var focusesAtEnd = false

    func makeNSView(context: Context) -> NSTextField {
        let cell = OwnedEditorCell(textCell: "")
        cell.isEditable = true
        cell.isScrollable = true
        cell.usesSingleLineMode = true
        let field = NSTextField()
        field.cell = cell
        field.focusRingType = .none
        field.placeholderString = Localized.Repo.summary
        field.delegate = context.coordinator
        field.setAccessibilityIdentifier(AID.CommitBox.summary)
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        if focusesAtEnd {
            DispatchQueue.main.async {
                field.window?.makeFirstResponder(field)
                guard let editor = field.currentEditor() else { return }
                editor.selectedRange = NSRange(location: field.stringValue.utf16.count, length: 0)
                editor.scrollRangeToVisible(editor.selectedRange)
            }
        }
        return field
    }

    func updateNSView(_ field: NSTextField, context: Context) {
        context.coordinator.parent = self
        context.coordinator.show(text, in: field)
        if field.font != font {
            field.font = font
        }
        field.isEnabled = context.environment.isEnabled
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(parent: self)
    }

    final class Coordinator: NSObject, NSTextFieldDelegate {
        var parent: CommitSummaryField
        private var shownText: String?
        private var isReplacingText = false

        init(parent: CommitSummaryField) {
            self.parent = parent
        }

        /// The field runs ahead of the binding while an input method composes, so only a changed summary replaces its text.
        func show(_ text: String, in field: NSTextField) {
            guard shownText != text else { return }
            shownText = text
            guard field.stringValue != text else { return }
            // Replacing text that is being composed commits it first, which reports the old text as a change.
            isReplacingText = true
            field.stringValue = text
            isReplacingText = false
        }

        func controlTextDidChange(_ notification: Notification) {
            guard !isReplacingText, let field = notification.object as? NSTextField else { return }
            shownText = field.stringValue
            parent.text = field.stringValue
        }
    }
}

private final class OwnedEditorCell: NSTextFieldCell {
    private lazy var editor: NSTextView = {
        let editor = NSTextView(usingTextLayoutManager: false)
        editor.isFieldEditor = true
        return editor
    }()

    override func fieldEditor(for _: NSView) -> NSTextView? {
        editor
    }
}
