import AppKit
import JayJayCore

extension NSAttributedString.Key {
    static let diffWordHighlightColor = NSAttributedString.Key("jayjay.diff.wordHighlightColor")
}

func diffSpanAttributes(
    for span: DiffSpan,
    lineStyle: DiffSpanStyle,
    conflictKind: ConflictLineKind,
    reflowed: Bool,
    font: NSFont,
    theme: DiffColors
) -> [NSAttributedString.Key: Any] {
    let color = theme.spanText(span, lineStyle: lineStyle, conflictKind: conflictKind)
    var attrs: [NSAttributedString.Key: Any] = [
        .font: font,
        .foregroundColor: reflowed ? color.withAlphaComponent(0.6) : color
    ]
    let wordBg = theme.spanBackground(span)
    if wordBg != .clear {
        attrs[.diffWordHighlightColor] = wordBg
    }
    if let tooltip = span.tooltip {
        attrs[.toolTip] = tooltip
    }
    return attrs
}
