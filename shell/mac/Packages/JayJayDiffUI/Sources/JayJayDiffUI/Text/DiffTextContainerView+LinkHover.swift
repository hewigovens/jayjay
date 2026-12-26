import AppKit

extension DiffTextContainerView {
    /// Temporary attributes keep the hover underline out of the text storage, so link styling never dirties the rendered diff.
    func updateLinkHover(at locationInWindow: NSPoint, modifiers: NSEvent.ModifierFlags) {
        guard let layoutManager = textView.layoutManager,
              let index = characterIndex(at: locationInWindow),
              let range = linkRange(at: index) ?? (modifiers.contains(.command) ? symbolHit(at: index)?.characterRange : nil)
        else {
            clearLinkHover()
            return
        }
        if hoveredLinkRange == range {
            return
        }
        clearLinkHover()
        layoutManager.addTemporaryAttribute(
            .underlineStyle,
            value: NSUnderlineStyle.single.rawValue,
            forCharacterRange: range
        )
        hoveredLinkRange = range
    }

    func characterIndex(at locationInWindow: NSPoint) -> Int? {
        guard let layoutManager = textView.layoutManager,
              let textContainer = textView.textContainer,
              let storage = textView.textStorage
        else { return nil }
        var point = textView.convert(locationInWindow, from: nil)
        guard textView.visibleRect.contains(point) else { return nil }
        point.x -= textView.textContainerInset.width
        point.y -= textView.textContainerInset.height

        let glyphIndex = layoutManager.glyphIndex(for: point, in: textContainer)
        let glyphRect = layoutManager.boundingRect(
            forGlyphRange: NSRange(location: glyphIndex, length: 1),
            in: textContainer
        )
        guard glyphRect.contains(point) else { return nil }
        let index = layoutManager.characterIndexForGlyph(at: glyphIndex)
        return index < storage.length ? index : nil
    }

    private func linkRange(at index: Int) -> NSRange? {
        var range = NSRange(location: NSNotFound, length: 0)
        guard textView.textStorage?.attribute(.link, at: index, effectiveRange: &range) != nil else { return nil }
        return range
    }

    func clearLinkHover() {
        guard let hoveredLinkRange, let layoutManager = textView.layoutManager else {
            hoveredLinkRange = nil
            return
        }
        let length = textView.textStorage?.length ?? 0
        let clamped = NSIntersectionRange(hoveredLinkRange, NSRange(location: 0, length: length))
        if clamped.length > 0 {
            layoutManager.removeTemporaryAttribute(.underlineStyle, forCharacterRange: clamped)
        }
        self.hoveredLinkRange = nil
    }
}
