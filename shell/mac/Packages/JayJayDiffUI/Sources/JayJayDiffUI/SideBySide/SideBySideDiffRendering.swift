import AppKit
import JayJayCore

extension SideBySideRepresentable {
    func makeContainer() -> DiffTextContainerView {
        let gutterContainer = NSTextContainer(
            containerSize: NSSize(width: 0, height: CGFloat.greatestFiniteMagnitude)
        )
        gutterContainer.widthTracksTextView = true
        gutterContainer.lineFragmentPadding = 0

        let gutterScrollView = DiffScrollView()
        gutterScrollView.hasVerticalScroller = false
        gutterScrollView.hasHorizontalScroller = false
        gutterScrollView.autohidesScrollers = true
        gutterScrollView.drawsBackground = false

        let gutterTextView = gutterContainer.makeTextKit1View(DiffLayoutManager()) {
            DiffGutterTextView(frame: gutterScrollView.bounds, textContainer: $0)
        }
        gutterTextView.isEditable = false
        gutterTextView.isSelectable = false
        gutterTextView.isVerticallyResizable = true
        gutterTextView.isHorizontallyResizable = false
        gutterTextView.autoresizingMask = [.width]
        gutterTextView.textContainerInset = NSSize(width: 8, height: 0)
        gutterTextView.drawsBackground = false
        gutterTextView.minSize = NSSize(width: 0, height: 0)
        gutterTextView.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        gutterScrollView.documentView = gutterTextView

        let scrollView = DiffScrollView()
        scrollView.hasVerticalScroller = true
        scrollView.hasHorizontalScroller = false
        scrollView.autohidesScrollers = true
        scrollView.drawsBackground = false

        let textContainer = NSTextContainer(
            containerSize: NSSize(width: 0, height: CGFloat.greatestFiniteMagnitude)
        )
        textContainer.widthTracksTextView = true
        textContainer.lineFragmentPadding = 0

        let textView = textContainer.makeTextKit1View(DiffLayoutManager()) {
            DiffTextView(frame: scrollView.bounds, textContainer: $0)
        }
        textView.isEditable = false
        textView.isSelectable = true
        textView.isVerticallyResizable = true
        textView.isHorizontallyResizable = false
        textView.autoresizingMask = [.width]
        textView.textContainerInset = NSSize(width: 4, height: 0)
        textView.drawsBackground = false
        textView.usesFindBar = true
        textView.isIncrementalSearchingEnabled = true
        textView.identifier = NSUserInterfaceItemIdentifier("diffTextView")
        textView.setAccessibilityIdentifier("diff.sideBySide")
        textView.minSize = NSSize(width: 0, height: 0)
        textView.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        scrollView.documentView = textView

        return DiffTextContainerView(
            gutterScrollView: gutterScrollView,
            gutterTextView: gutterTextView,
            scrollView: scrollView,
            textView: textView
        )
    }
}

func appendTextLine(
    to str: NSMutableAttributedString,
    spans: [DiffSpan],
    style: DiffSpanStyle,
    conflictKind: ConflictLineKind,
    reflowed: Bool = false,
    contextRegion: ContextRegion? = nil,
    enablesContextExpansion: Bool = false,
    font: NSFont,
    theme: DiffColors,
    bgColors: inout [NSColor]
) {
    if style == .separator {
        str.append(DiffContextExpansionLink.separatorString(
            text: spans.first?.text ?? "",
            region: contextRegion,
            enablesExpansion: enablesContextExpansion,
            font: font,
            foregroundColor: theme.gutterText
        ))
        bgColors.append(theme.separatorBg)
        return
    }

    if let label = conflictLabel(spans: spans, kind: conflictKind) {
        str.append(NSAttributedString(
            string: "\(conflictDisplayLine(label: label, kind: conflictKind))\n",
            attributes: conflictLineAttributes(kind: conflictKind, font: font, theme: theme)
        ))
    } else if spans.isEmpty {
        str.append(NSAttributedString(string: "\n", attributes: [.font: font]))
    } else {
        for span in spans.localizingFileSizes(locale: .current) {
            let attrs = diffSpanAttributes(
                for: span,
                lineStyle: style,
                conflictKind: conflictKind,
                reflowed: reflowed,
                font: font,
                theme: theme
            )
            str.append(NSAttributedString(string: span.text, attributes: attrs))
        }
        str.append(NSAttributedString(string: "\n", attributes: [.font: font]))
    }

    bgColors.append(theme.codeBg(style, conflictKind: conflictKind, reflowed: reflowed))
}

func appendGutterLine(
    to str: NSMutableAttributedString,
    entries: inout [DiffGutterTextView.Entry],
    lineNumber: UInt32?,
    style: DiffSpanStyle,
    attrs: [NSAttributedString.Key: Any],
    inset: CGFloat,
    trailingPadding: CGFloat,
    width: inout CGFloat
) {
    if style == .separator {
        let start = str.length
        str.append(NSAttributedString(string: "\n", attributes: attrs))
        entries.append(.init(
            style: style,
            range: NSRange(location: start, length: str.length - start),
            lineNumber: entries.count + 1
        ))
        return
    }

    let number = lineNumber.map(String.init) ?? ""
    let line = NSMutableAttributedString(string: number, attributes: attrs)
    line.append(NSAttributedString(string: "\n", attributes: attrs))
    let start = str.length
    str.append(line)
    entries.append(.init(
        style: style,
        range: NSRange(location: start, length: str.length - start),
        lineNumber: entries.count + 1
    ))

    let numberWidth = (number as NSString).size(withAttributes: attrs).width
    width = max(width, ceil(inset + numberWidth + trailingPadding + inset))
}
