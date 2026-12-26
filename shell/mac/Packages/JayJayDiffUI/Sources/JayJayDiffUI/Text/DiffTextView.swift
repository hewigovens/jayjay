import AppKit
import JayJayCore

final class DiffTextView: NSTextView {
    weak var findPartner: DiffTextView?
    var copyRows: [DiffCopyRow] = []
    /// Copy requests the legacy names, which never equal the modern constants; Copy Style's font and ruler requests stay with super.
    private static let textTypes: Set<NSPasteboard.PasteboardType> = [
        .string, .rtf, .init("NSStringPboardType"), .init("NeXT Rich Text Format v1.0 pasteboard type")
    ]

    override func writeSelection(to pboard: NSPasteboard, types: [NSPasteboard.PasteboardType]) -> Bool {
        guard !copyRows.isEmpty, types.contains(where: Self.textTypes.contains), let storage = textStorage else {
            return super.writeSelection(to: pboard, types: types)
        }
        let text = NSMutableAttributedString()
        for (ix, range) in selectedRanges.enumerated() {
            if ix > 0 {
                text.append(NSAttributedString(string: "\n"))
            }
            text.append(storage.copyText(in: range.rangeValue, rows: copyRows))
        }
        pboard.declareTypes([.rtf, .string], owner: nil)
        let rtf = text.rtf(from: NSRange(location: 0, length: text.length))
        return rtf.map { pboard.setData($0, forType: .rtf) } == true && pboard.setString(text.string, forType: .string)
    }

    private var container: DiffTextContainerView? {
        enclosingScrollView?.superview as? DiffTextContainerView
    }

    override func mouseDown(with event: NSEvent) {
        if container?.findSymbol(for: event) != true {
            super.mouseDown(with: event)
        }
    }

    override func menu(for event: NSEvent) -> NSMenu? {
        var items: [NSMenuItem] = []
        if let container,
           let index = container.characterIndex(at: event.locationInWindow),
           container.symbolHit(at: index) != nil
        {
            let definition = NSMenuItem(title: Localized.Menu.goToDefinition, action: #selector(goToDefinition), keyEquivalent: "")
            definition.tag = index
            items.append(definition)
        }
        items.append(NSMenuItem(title: Localized.Menu.findEllipsis, action: #selector(findSelection), keyEquivalent: ""))
        items.forEach { $0.target = self }
        let menu = super.menu(for: event) ?? NSMenu()
        for item in (items + [.separator()]).reversed() {
            menu.insertItem(item, at: 0)
        }
        return menu
    }

    /// Searches for the selected text, which a right-click on a word has just selected.
    @objc func findSelection(_ sender: Any?) {
        window?.makeFirstResponder(self)
        let selection = (string as NSString).substring(with: selectedRange())
        let actions: [NSFindPanelAction] = selection.isEmpty || selection.contains(where: \.isNewline)
            ? [.showFindPanel]
            : [.setFindString, .showFindPanel]
        for action in actions {
            let item = NSMenuItem()
            item.tag = Int(action.rawValue)
            performFindPanelAction(item)
        }
    }

    @objc private func goToDefinition(_ sender: NSMenuItem) {
        // Looked up again, since the diff can reload while the menu is open.
        if let container, let hit = container.symbolHit(at: sender.tag) {
            container.find(hit)
        }
    }

    override func mouseMoved(with event: NSEvent) {
        super.mouseMoved(with: event)
        if event.modifierFlags.contains(.command), container?.hoveredLinkRange != nil {
            NSCursor.pointingHand.set()
        }
    }

    override func setFrameSize(_ newSize: NSSize) {
        pinningClipOrigin { super.setFrameSize(newSize) }
    }

    override func draw(_ dirtyRect: NSRect) {
        (layoutManager as? DiffLayoutManager)?.drawRowColors(in: dirtyRect, of: self, from: 0)
        super.draw(dirtyRect)
    }

    private(set) var finder: NSTextFinder?

    var showsFindHighlights = false {
        didSet {
            if !showsFindHighlights {
                hasCurrentFindSelection = false
                activeFindQuery = nil
                hasObservedFindBarVisible = false
                stopFindPasteboardMonitoring()
            }
            applySelectionAttributes()
            invalidateFindHighlights()
        }
    }

    var activeFindQuery: String? {
        didSet {
            if activeFindQuery != oldValue {
                syncFindSelectionState(scrollToCurrent: false)
            }
        }
    }

    var hasCurrentFindSelection = false {
        didSet {
            applySelectionAttributes()
            invalidateFindHighlights()
        }
    }

    var findPasteboardChangeCount = NSPasteboard(name: .find).changeCount
    var findPasteboardTimer: Timer?
    var pendingFindSelection: DispatchWorkItem?
    var hasObservedFindBarVisible = false
    var findSelectionBackgroundColor = NSColor.selectedTextBackgroundColor
    var findSelectionAttributes: [NSAttributedString.Key: Any] = [
        .backgroundColor: NSColor.selectedTextBackgroundColor,
        .foregroundColor: NSColor.selectedTextColor
    ]
    let defaultSelectionAttributes: [NSAttributedString.Key: Any] = [
        .backgroundColor: NSColor.selectedTextBackgroundColor,
        .foregroundColor: NSColor.selectedTextColor
    ]

    func configureFindSelectionColors(_ theme: DiffColors) {
        findSelectionBackgroundColor = theme.findCurrentMatchBg
        findSelectionAttributes = [
            .backgroundColor: theme.findCurrentMatchBg,
            .foregroundColor: theme.findCurrentMatchText
        ]
        applySelectionAttributes()
    }

    var selectionHighlightBackgroundColor: NSColor {
        hasCurrentFindSelection ? findSelectionBackgroundColor : .selectedTextBackgroundColor
    }

    override func performFindPanelAction(_ sender: Any?) {
        let action = findAction(sender)
        if action == .next || action == .previous {
            activateFindSession(propagate: true)
            performFinderAction(action)
            syncActiveFindQueryFromPasteboard(propagate: true)
            syncFindSelectionState(scrollToCurrent: true)
            return
        }

        let shouldTrackFind = action?.usesDiffFindHighlights ?? true
        if shouldTrackFind {
            activateFindSession(propagate: true)
        }
        performFinderAction(action)
        if shouldTrackFind {
            syncActiveFindQueryFromPasteboard(propagate: true)
            scheduleDebouncedFindSelection()
            DispatchQueue.main.async { [weak self] in
                self?.syncActiveFindQueryFromPasteboard(propagate: true)
                self?.scheduleDebouncedFindSelection()
            }
        } else {
            invalidateFindHighlights()
        }
    }

    /// NSTextView's own finder greys out everything but the matches, which hides the diff's colors.
    private func performFinderAction(_ action: NSFindPanelAction?) {
        guard let action = action.flatMap({ NSTextFinder.Action(rawValue: Int($0.rawValue)) }) else { return }
        let finder = finder ?? makeFinder()
        self.finder = finder
        finder.performAction(action)
    }

    private func makeFinder() -> NSTextFinder {
        let finder = NSTextFinder()
        finder.client = self
        finder.findBarContainer = enclosingScrollView
        finder.isIncrementalSearchingEnabled = true
        finder.incrementalSearchingShouldDimContentView = false
        return finder
    }

    override func cancelOperation(_ sender: Any?) {
        endFindSession(propagate: true)
        if enclosingScrollView?.isFindBarVisible == true {
            finder?.performAction(.hideFindInterface)
        } else {
            super.cancelOperation(sender)
        }
    }

    override func setSelectedRange(_ charRange: NSRange) {
        super.setSelectedRange(charRange)
        if showsFindHighlights {
            syncFindSelectionState(scrollToCurrent: false)
        }
    }

    override func setSelectedRange(
        _ charRange: NSRange,
        affinity: NSSelectionAffinity,
        stillSelecting stillSelectingFlag: Bool
    ) {
        super.setSelectedRange(charRange, affinity: affinity, stillSelecting: stillSelectingFlag)
        if showsFindHighlights, !stillSelectingFlag {
            syncFindSelectionState(scrollToCurrent: false)
        }
    }

    override func setSelectedRanges(
        _ ranges: [NSValue],
        affinity: NSSelectionAffinity,
        stillSelecting stillSelectingFlag: Bool
    ) {
        super.setSelectedRanges(ranges, affinity: affinity, stillSelecting: stillSelectingFlag)
        if showsFindHighlights, !stillSelectingFlag {
            syncFindSelectionState(scrollToCurrent: false)
        }
    }

    deinit {
        pendingFindSelection?.cancel()
        stopFindPasteboardMonitoring()
        // The finder does not retain or zero these.
        finder?.client = nil
        finder?.findBarContainer = nil
    }
}

/// NSTextView already implements what the finder asks its client for.
extension DiffTextView: NSTextFinderClient {}

extension NSTextView {
    func applyFindSelectionColors(_ theme: DiffColors) {
        if let diffTextView = self as? DiffTextView {
            diffTextView.configureFindSelectionColors(theme)
        }
    }
}
