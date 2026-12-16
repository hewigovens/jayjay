import AppKit

private struct DiffStripeRun {
    var color: NSColor
    var rect: NSRect

    func canMerge(color nextColor: NSColor, rect nextRect: NSRect) -> Bool {
        color.isEqual(nextColor)
            && abs(rect.minX - nextRect.minX) < 0.5
            && abs(rect.width - nextRect.width) < 0.5
            && nextRect.minY <= rect.maxY + 0.5
    }

    mutating func merge(_ nextRect: NSRect) {
        rect = rect.union(nextRect)
    }
}

extension DiffLayoutManager {
    /// Called from the view's `draw`, because AppKit clips `drawBackground` to the text container and would leave its insets uncolored.
    func drawRowColors(in dirtyRect: NSRect, of textView: NSTextView, from minX: CGFloat) {
        guard let textStorage, let textContainer = textView.textContainer else { return }
        let origin = textView.textContainerOrigin
        let rowWidth = lineBackgroundFillWidth - minX
        let visibleGlyphs = glyphRange(
            forBoundingRect: NSRect(
                x: 0,
                y: dirtyRect.minY - origin.y,
                width: textContainer.size.width,
                height: dirtyRect.height
            ),
            in: textContainer
        )
        let fullText = textStorage.string as NSString
        let starts = lineStarts(of: textStorage)
        let visibleChars = characterRange(forGlyphRange: visibleGlyphs, actualGlyphRange: nil)
        var lineIndex = Self.lineIndex(containing: visibleChars.location, starts: starts)
        var stripeRuns: [DiffStripeRun] = []

        while lineIndex < starts.count, starts[lineIndex] <= NSMaxRange(visibleChars) {
            let lineRange = fullText.lineRange(for: NSRange(location: starts[lineIndex], length: 0))
            let lineGlyphs = glyphRange(forCharacterRange: lineRange, actualCharacterRange: nil)
            let rowColor = lineBgColors[safe: lineIndex] ?? .clear
            let stripeColor = lineStripeColors[safe: lineIndex] ?? .clear
            enumerateLineFragments(forGlyphRange: lineGlyphs) { lineRect, _, _, fragmentGlyphs, _ in
                guard NSIntersectionRange(fragmentGlyphs, visibleGlyphs).length > 0 else { return }
                var rect = NSRect(x: minX, y: lineRect.minY + origin.y, width: rowWidth, height: lineRect.height)
                if rowColor != .clear {
                    rowColor.setFill()
                    rect.fill()
                }
                if self.hoveredRowIndices.contains(lineIndex) {
                    self.hoverBgColor.setFill()
                    rect.fill()
                }
                if self.lineStripeWidth > 0, stripeColor != .clear {
                    rect.size.width = self.lineStripeWidth
                    if let last = stripeRuns.last, last.canMerge(color: stripeColor, rect: rect) {
                        stripeRuns[stripeRuns.count - 1].merge(rect)
                    } else {
                        stripeRuns.append(DiffStripeRun(color: stripeColor, rect: rect))
                    }
                }
            }
            lineIndex += 1
        }

        for run in stripeRuns {
            run.color.setFill()
            run.rect.fill()
        }
    }
}
