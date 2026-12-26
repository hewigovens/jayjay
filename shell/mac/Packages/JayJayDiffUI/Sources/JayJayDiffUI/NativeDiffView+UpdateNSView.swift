import AppKit
import JayJayCore
import SwiftUI

public extension NativeDiffView {
    func updateNSView(_ containerView: DiffTextContainerView, context: Context) {
        let gutterTextView = containerView.gutterTextView
        let textView = containerView.textView
        guard let gutterLayoutManager = gutterTextView.layoutManager as? DiffLayoutManager,
              let layoutManager = textView.layoutManager as? DiffLayoutManager
        else { return }

        let font = typography.font
        let theme = diffPalettes.colors(for: colorScheme)
        context.coordinator.onExpandContext = onExpandContext
        containerView.onFindSymbol = onFindSymbol
        containerView.scheduleLineReveal(lineReveal)
        containerView.applySelectionResetGeneration(resetSelectionGeneration)
        let selectionActions = gutterActions as? any DiffGutterSelectionActions
        let reviewActions = gutterActions as? any DiffGutterReviewActions
        let selectionRenderIdentity: NativeDiffContextCoordinator.SelectionRenderCache.Identity? = selectionActions.flatMap { actions in
            guard let contentGeneration else { return nil }
            return NativeDiffContextCoordinator.SelectionRenderCache.Identity(
                contentGeneration: contentGeneration,
                reserveNoteColumn: reserveNoteColumn,
                compactGutterWidth: compactGutterWidth,
                enablesContextExpansion: onExpandContext != nil,
                resetSelectionGeneration: resetSelectionGeneration,
                revealFeedback: revealFeedback,
                theme: theme,
                typography: typography,
                reduceMotion: reduceMotion,
                fitsContent: onContentHeightChanged != nil,
                currentSelectedLineRange: actions.currentSelectedLineRange
            )
        }
        if let selectionRenderIdentity,
           let selectionRenderCache = context.coordinator.selectionRenderCache,
           selectionRenderCache.identity == selectionRenderIdentity,
           let selectionActions
        {
            refreshSelectionGutter(
                containerView: containerView,
                gutterLayoutManager: gutterLayoutManager,
                layoutManager: layoutManager,
                selectionActions: selectionActions,
                cache: selectionRenderCache
            )
            containerView.onContentHeightChanged = onContentHeightChanged
            containerView.setFitsContent(onContentHeightChanged != nil)
            return
        }
        context.coordinator.selectionRenderCache = nil

        textView.applyFindSelectionColors(theme)
        let displayLines = displayLines ?? diffDisplayLines(lines: diff.lines)

        let showsLineCheckboxes = selectionActions != nil
        let reviewModeEnabled = !showsLineCheckboxes && (reviewActions?.reviewModeEnabled == true)
        // Only diff-edit's per-line checkbox column needs its own slot; review state paints the group stripe in the always-present leftmost column.
        let showsCheckboxColumn = showsLineCheckboxes
        var groupIndexAtLineNumber: [Int: UInt32] = [:]
        let groups = displayGroups ?? changeGroups(lines: displayLines)
        let groupsByIndex = Dictionary(uniqueKeysWithValues: groups.map { ($0.index, $0) })
        for group in groups {
            for lineNumber in Int(group.startLine) ... Int(group.endLine) {
                groupIndexAtLineNumber[lineNumber] = group.index
            }
        }

        let noteActions = gutterActions as? any DiffGutterNoteActions
        // The column is reserved whenever notes are possible, so adding or removing the first note never shifts the gutter.
        let loadsNoteMarkers = !showsLineCheckboxes && noteActions?.reviewNotesEnabled == true
        let showsNoteColumn = reserveNoteColumn || loadsNoteMarkers
        let noteSummariesByLine = loadsNoteMarkers
            ? noteSummariesByDisplayLine(displayLines: displayLines, groups: groups, notes: reviewNotes)
            : [:]
        configureGutterInteractions(
            gutterTextView,
            displayLines: displayLines,
            groupsByIndex: groupsByIndex,
            selectionActions: selectionActions
        )
        if reviewModeEnabled, let reviewActions {
            gutterTextView.groupIndexAtLineNumber = groupIndexAtLineNumber
            gutterTextView.toggleReviewCheckbox = { groupIdx in
                reviewActions.toggleHunkReviewed(groupIndex: groupIdx)
            }
        } else {
            gutterTextView.groupIndexAtLineNumber = [:]
            gutterTextView.toggleReviewCheckbox = nil
        }
        gutterTextView.onNoteClicked = noteActions.map { actions in
            { [weak gutterTextView] lineNumber, rect in
                guard let gutterTextView, let notes = noteSummariesByLine[lineNumber] else { return }
                presentReviewNotePopover(from: gutterTextView, at: rect, notes: notes, actions: actions)
            }
        }

        let reviewStates = reviewModeEnabled ? reviewActions.map { actions in
            groupsByIndex.mapValues { actions.hunkReviewState(groupIndex: $0.index) }
        } : nil
        // Lazy stack placement can update every visible card several times without changing its pixels, so the actions are rebound above.
        let stackedRender = onContentHeightChanged != nil && !showsLineCheckboxes && !diff.lines.isEmpty
            ? NativeDiffContextCoordinator.StackedRender(
                locale: Localized.locale,
                lines: displayLines,
                groups: groups,
                reviewStates: reviewStates,
                notes: noteSummariesByLine,
                showsNoteColumn: showsNoteColumn,
                compactGutterWidth: compactGutterWidth,
                showsChangeMarkers: showsChangeMarkers,
                enablesContextExpansion: onExpandContext != nil,
                theme: theme,
                typography: typography,
                selection: gutterActions?.currentSelectedLineRange
            ) : nil
        containerView.onContentHeightChanged = onContentHeightChanged
        if let stackedRender, stackedRender == context.coordinator.stackedRender {
            if containerView.onContentLayoutChanged == nil, let gutter = context.coordinator.stackedGutter {
                installGutterRenderer(
                    containerView: containerView, gutterLayoutManager: gutterLayoutManager,
                    layoutManager: layoutManager, context: gutter, reusingLayout: true
                )
                containerView.reportContentHeightIfNeeded(contentChanged: true)
            }
            containerView.scheduleRevealFeedback(revealFeedback, reduceMotion: reduceMotion)
            return
        }
        context.coordinator.stackedRender = stackedRender

        let gutterParagraphStyle = NSMutableParagraphStyle()
        gutterParagraphStyle.alignment = .left
        let gutterAttrs: [NSAttributedString.Key: Any] = [
            .font: font,
            .foregroundColor: theme.gutterText,
            .paragraphStyle: gutterParagraphStyle
        ]

        let viewportAnchor = containerView.captureViewportAnchor()
        let notedLines = Set(noteSummariesByLine.keys)
        let resolvedOnlyLines = Set(
            noteSummariesByLine.filter { $0.value.allSatisfy(\.isResolved) }.keys
        )
        let renderRows = diffRenderRows(displayLines: displayLines, notesByLine: noteSummariesByLine)
        let noteDotWidth = ("● " as NSString).size(withAttributes: [.font: font]).width
        let noteParagraphStyle = { (indent: String, isFirst: Bool, isLast: Bool) -> NSParagraphStyle in
            let style = NSMutableParagraphStyle()
            // Text starts at the anchor line's first character, inset past the bubble's rounded edge.
            let textStart = (indent as NSString).size(withAttributes: [.font: font]).width
                + DiffNoteBubbleMetrics.innerPadding
            style.firstLineHeadIndent = textStart
            style.headIndent = textStart
            if isFirst {
                style.paragraphSpacingBefore = DiffNoteBubbleMetrics.verticalSpacing
            }
            if isLast {
                style.paragraphSpacing = DiffNoteBubbleMetrics.verticalSpacing
            }
            return style
        }

        let result = NSMutableAttributedString()
        let groupWidth = (NativeDiffGutterRenderContext.groupColumnText as NSString)
            .size(withAttributes: [.font: font]).width
        let groupStripeWidth: CGFloat = 6
        let checkboxWidth = max(
            ("✓ " as NSString).size(withAttributes: [.font: font]).width,
            ("□ " as NSString).size(withAttributes: [.font: font]).width
        )
        let gutterHorizontalInset = gutterTextView.textContainerInset.width
        let gutterTrailingPadding: CGFloat = 10
        let measuredLineDigits = displayLines.reduce(into: 1) { digits, line in
            let lineNumber = max(line.oldLineNo ?? 0, line.newLineNo ?? 0)
            digits = max(digits, String(lineNumber).count)
        }
        let maxLineDigits = compactGutterWidth ? 1 : measuredLineDigits
        var contentLineBgColors: [NSColor] = []
        var viewportLineLocations: [DiffViewportLineLocation] = []

        var noteBubbleRanges: [NSRange] = []
        var noteBubbleStart = 0
        for row in renderRows {
            guard case let .line(line, _) = row else {
                if case let .note(text, indent, isFirst, isLast) = row {
                    if isFirst {
                        noteBubbleStart = result.length
                    }
                    result.append(NSAttributedString(string: "\(text)\n", attributes: [
                        .font: font,
                        .foregroundColor: NSColor.labelColor,
                        .paragraphStyle: noteParagraphStyle(indent, isFirst, isLast)
                    ]))
                    if isLast {
                        noteBubbleRanges.append(NSRange(
                            location: noteBubbleStart, length: result.length - noteBubbleStart
                        ))
                    }
                    // The bubble draws its own background; a full-width band here would read as part of the diff.
                    contentLineBgColors.append(.clear)
                }
                continue
            }
            appendNativeDiffLine(
                line,
                to: result,
                context: NativeDiffLineRenderContext(
                    font: font,
                    theme: theme,
                    enablesContextExpansion: onExpandContext != nil
                ),
                bgColors: &contentLineBgColors,
                viewportLineLocations: &viewportLineLocations
            )
        }

        if diff.lines.isEmpty {
            result.append(NSAttributedString(
                string: Localized.Diff.noDifferences,
                attributes: [.font: font, .foregroundColor: NSColor.secondaryLabelColor]
            ))
            contentLineBgColors.append(.clear)
        }

        layoutManager.lineBgColors = contentLineBgColors
        layoutManager.lineStripeColors = renderRows.map { row in
            switch row {
                case let .line(line, _): conflictStripe(conflictKind: line.conflictKind, theme: theme)
                case .note: NSColor.clear
            }
        }
        layoutManager.noteBubbleRanges = noteBubbleRanges
        layoutManager.noteBubbleFill = theme.noteRowBg
        layoutManager.noteBubbleStroke = NSColor.systemOrange.withAlphaComponent(0.35)
        layoutManager.lineStripeWidth = 3
        layoutManager.selectedRangeBgColor = .selectedTextBackgroundColor
        layoutManager.findMatchBgColor = .findHighlightColor
        gutterTextView.groupHitWidth = groupWidth
        gutterTextView.checkboxHitStart = groupWidth
        gutterTextView.checkboxHitWidth = showsCheckboxColumn ? checkboxWidth : 0
        let noteColumnWidth = showsNoteColumn ? noteDotWidth : 0
        gutterTextView.notedLines = notedLines
        gutterTextView.noteHitStart = groupWidth
        gutterTextView.noteHitWidth = noteColumnWidth
        gutterLayoutManager.selectionHighlightLeadingInset = groupWidth + noteColumnWidth
            + (showsCheckboxColumn ? checkboxWidth : 0)
        for manager in [layoutManager, gutterLayoutManager] {
            manager.setLineSpacing(typography.lineSpacing, for: font)
        }
        let movedRows = renderRows.map { row in
            if case let .line(line, _) = row {
                DiffMovedRowInfo(line)
            } else {
                DiffMovedRowInfo.none
            }
        }
        let movedBadges = DiffMovedBadge.badges(rows: movedRows, counterparts: movedRows)
        let badgeFont = DiffMovedBadgeButton.fittedFont(
            typography.interfaceFont,
            maxHeight: layoutManager.rowHeight(for: font)
        )
        (textView.textContainer as? DiffTextContainer)?.reserveMovedBadgeSpace(
            for: movedBadges, in: result.string as NSString, font: badgeFont
        )
        textView.replaceContents(with: result)
        containerView.setMovedBadges(movedBadges, font: badgeFont) { [weak containerView] line in
            containerView?.revealLine(line)
        }
        containerView.setViewportLineLocations(
            viewportLineLocations,
            restoring: viewportAnchor
        )
        containerView.scheduleRevealFeedback(
            revealFeedback,
            reduceMotion: reduceMotion
        )

        let gutterContext = NativeDiffGutterRenderContext(
            content: .init(
                lines: displayLines,
                rows: renderRows,
                visualLineCounts: []
            ),
            style: .init(
                font: font,
                theme: theme,
                gutterAttrs: gutterAttrs,
                gutterParagraphStyle: gutterParagraphStyle,
                maxLineDigits: maxLineDigits
            ),
            layout: .init(
                groupStripeWidth: groupStripeWidth,
                gutterHorizontalInset: gutterHorizontalInset,
                gutterTrailingPadding: gutterTrailingPadding,
                showsCheckboxColumn: showsCheckboxColumn,
                showsNoteColumn: showsNoteColumn,
                showsChangeMarkers: showsChangeMarkers
            ),
            review: .init(
                groupIndexAtLineNumber: groupIndexAtLineNumber,
                reviewStates: reviewStates,
                notedLines: notedLines,
                resolvedOnlyLines: resolvedOnlyLines,
                currentSelectedLineRange: gutterActions?.currentSelectedLineRange
            )
        )
        context.coordinator.stackedGutter = stackedCache == nil ? nil : gutterContext
        if let selectionRenderIdentity {
            context.coordinator.selectionRenderCache = .init(
                identity: selectionRenderIdentity,
                gutterContext: gutterContext,
                groupsByIndex: groupsByIndex
            )
        }

        containerView.setFitsContent(onContentHeightChanged != nil)
        installGutterRenderer(
            containerView: containerView,
            gutterLayoutManager: gutterLayoutManager,
            layoutManager: layoutManager,
            context: gutterContext
        )
        containerView.reportContentHeightIfNeeded(contentChanged: stackedRender != nil)
    }
}
