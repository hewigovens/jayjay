import AppKit
import JayJayCore

/// Remembers the last measured description, because the header asks for its height several times per update.
@MainActor
final class DescriptionMeasure {
    private struct Input: Equatable {
        let description: String
        let font: NSFont
        let width: CGFloat
    }

    private var last: (input: Input, height: CGFloat)?

    func bodyHeight(of description: String, font: NSFont, width: CGFloat) -> CGFloat {
        let input = Input(description: description, font: font, width: width)
        if let last, last.input == input { return last.height }
        // The start of a huge message is enough to overflow any pane.
        let body = String(commitBody(message: description).prefix(20000))
        let height = NSAttributedString(string: body, attributes: [.font: font]).boundingRect(
            with: CGSize(width: width, height: .greatestFiniteMagnitude), options: [.usesLineFragmentOrigin, .usesFontLeading]
        ).height
        last = (input, height)
        return height
    }
}
