import AppKit
import JayJayCore

struct PaneAccumulator {
    let pane: PaneViews
    let text = NSMutableAttributedString()
    let gutter = NSMutableAttributedString()
    var entries: [DiffGutterTextView.Entry] = []
    var width: CGFloat = 0
    var colors: [NSColor] = []
    var gutterColors: [NSColor] = []
    var stripes: [NSColor] = []
    var viewportLineLocations: [DiffViewportLineLocation] = []
    var movedRows: [DiffMovedRowInfo] = []

    mutating func append(
        _ side: RowSide,
        contextRegion: ContextRegion?,
        viewportIdentity: DiffViewportLineIdentity?,
        enablesContextExpansion: Bool,
        font: NSFont,
        theme: DiffColors,
        gutterAttrs: [NSAttributedString.Key: Any],
        trailingPadding: CGFloat
    ) {
        let textStart = text.length
        appendTextLine(
            to: text,
            spans: side.spans,
            style: side.style,
            conflictKind: side.conflictKind,
            reflowed: side.reflowed,
            contextRegion: contextRegion,
            enablesContextExpansion: enablesContextExpansion,
            font: font,
            theme: theme,
            bgColors: &colors
        )
        if let viewportIdentity {
            viewportLineLocations.append(DiffViewportLineLocation(
                identity: viewportIdentity,
                characterRange: NSRange(
                    location: textStart,
                    length: text.length - textStart
                ),
                spans: side.conflictKind == .none ? side.spans : [],
                sourceLine: DiffSourceLine(style: side.style, identity: viewportIdentity)
            ))
        }
        gutterColors.append(theme.lineBg(side.style, conflictKind: side.conflictKind))
        stripes.append(conflictStripe(conflictKind: side.conflictKind, theme: theme))
        movedRows.append(DiffMovedRowInfo(side))
        appendGutterLine(
            to: gutter,
            entries: &entries,
            lineNo: side.lineNo,
            style: side.style,
            attrs: gutterAttrs,
            inset: pane.gutterTextView.textContainerInset.width,
            trailingPadding: trailingPadding,
            width: &width
        )
    }

    func installMovedBadges(counterparts: PaneAccumulator, font: NSFont) {
        let target = counterparts.pane.container
        let badges = DiffMovedBadge.badges(rows: movedRows, counterparts: counterparts.movedRows)
        pane.container.setMovedBadges(badges, font: font) { [weak target] line in
            target?.revealLine(line)
        }
    }

    func commit(restoring anchor: DiffViewportAnchor?) {
        pane.textLayout.lineBgColors = colors
        pane.textLayout.lineStripeColors = stripes
        pane.textLayout.lineStripeWidth = 3
        pane.gutterLayout.lineBgColors = gutterColors
        pane.gutterLayout.lineStripeColors = stripes
        pane.gutterLayout.lineStripeWidth = 3
        pane.textView.replaceContents(with: text)
        pane.gutterTextView.textStorage?.setAttributedString(gutter)
        pane.gutterTextView.entries = entries
        pane.container.updateGutterWidth(max(DiffGutterMetrics.minimumUnifiedWidth, width))
        pane.container.setViewportLineLocations(
            viewportLineLocations,
            restoring: anchor
        )
    }
}
