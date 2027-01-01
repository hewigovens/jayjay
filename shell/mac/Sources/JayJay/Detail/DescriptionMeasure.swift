import AppKit
import JayJayCore

/// Remembers the last description's layout, because the header asks for it several times per update.
@MainActor
final class DescriptionMeasure {
    private struct Input: Equatable {
        let description: String
        let font: NSFont
        let pane: DescriptionPane
    }

    private var last: (input: Input, layout: DescriptionLayout)?

    func layout(of description: String, font: NSFont, pane: DescriptionPane) -> DescriptionLayout {
        let input = Input(description: description, font: font, pane: pane)
        if let last, last.input == input { return last.layout }
        // The start of a huge message is enough to overflow any pane.
        let body = NSAttributedString(string: String(commitBody(message: description).prefix(20000)), attributes: [.font: font])
        let layout = descriptionLayout(
            pane: pane,
            besideHeight: descriptionTextWidthBesideCard(pane: pane).map(body.height),
            fullHeight: body.height(width: pane.width)
        )
        last = (input, layout)
        return layout
    }
}

private extension NSAttributedString {
    func height(width: Float) -> Float {
        guard length > 0, width > 0 else { return 0 }
        return Float(boundingRect(
            with: CGSize(width: CGFloat(width), height: .greatestFiniteMagnitude), options: [.usesLineFragmentOrigin, .usesFontLeading]
        ).height)
    }
}

extension NSFont {
    var averageCharacterWidth: CGFloat {
        let sample = "the quick brown fox jumps over the lazy dog"
        return (sample as NSString).size(withAttributes: [.font: self]).width / CGFloat(sample.count)
    }
}
