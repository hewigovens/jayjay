import AppKit
import JayJayCore

extension DiffTextContainerView {
    struct SymbolHit {
        let symbol: PointedSymbol
        let name: String
        let characterRange: NSRange
        let line: DiffSourceLine
    }

    func symbolHit(at characterIndex: Int) -> SymbolHit? {
        guard onFindSymbol != nil,
              let line = DiffLogicalLine(at: characterIndex, in: self),
              let offset = line.offset(of: characterIndex)
        else { return nil }
        return symbolHit(at: offset, of: line)
    }

    private func symbolHit(at offset: Int, of line: DiffLogicalLine) -> SymbolHit? {
        guard let symbol = symbolAt(spans: line.spans, offset: UInt32(offset)) else { return nil }
        let range = NSRange(location: Int(symbol.start), length: Int(symbol.length))
        return SymbolHit(
            symbol: symbol,
            name: (line.text as NSString).substring(with: range),
            characterRange: line.characterRange(of: range),
            line: line.source
        )
    }

    /// Returns whether the click was on a name.
    func findSymbol(for event: NSEvent) -> Bool {
        guard event.modifierFlags.intersection(.deviceIndependentFlagsMask).subtracting(.capsLock) == .command,
              event.clickCount == 1,
              let index = characterIndex(at: event.locationInWindow),
              let hit = symbolHit(at: index)
        else { return false }
        find(hit)
        return true
    }

    public var selectedSymbol: DiffSelectedSymbol? {
        guard window != nil, let hit = selectedSymbolHit else { return nil }
        return DiffSelectedSymbol(name: hit.symbol.name, container: self)
    }

    func findSelectedSymbol() {
        guard window?.attachedSheet == nil, let hit = selectedSymbolHit else { return }
        revealText(in: hit.characterRange)
        find(hit)
    }

    /// Posted async: SwiftUI can redraw or remove the view inside an update pass, where observers must not change state.
    @objc func postSelectedSymbolChange() {
        DispatchQueue.main.async { [self] in
            NotificationCenter.default.post(name: .diffSelectedSymbolDidChange, object: self)
        }
    }

    private var selectedSymbolHit: SymbolHit? {
        let selection = textView.selectedRange()
        // New content resets the selection to the start, where nobody clicked.
        guard NSMaxRange(selection) > 0 else { return nil }
        guard selection.length > 0 else {
            return symbolHit(at: selection.location) ?? symbolHit(at: selection.location - 1)
        }
        guard let hit = symbolHit(at: NSMaxRange(selection) - 1) else { return nil }
        let isPartOfName = NSIntersectionRange(selection, hit.characterRange) == selection
        // A selection across wrapped rows holds their line breaks.
        let selected = (textView.string as NSString).substring(with: selection).filter { !$0.isNewline }
        return isPartOfName || selected == hit.symbol.name ? hit : nil
    }

    func find(_ hit: SymbolHit) {
        clearLinkHover()
        onFindSymbol?(DiffSymbolClick(
            symbol: hit.symbol.name,
            name: hit.name,
            line: hit.line,
            screenRect: textView.firstRect(forCharacterRange: hit.characterRange, actualRange: nil),
            window: window
        ))
    }

    /// Pressing ⌘ over a resting pointer moves no mouse, and the diff rarely has the keyboard focus that would tell it.
    func startObservingModifiers() {
        guard modifierMonitor == nil else { return }
        modifierMonitor = NSEvent.addLocalMonitorForEvents(matching: .flagsChanged) { [weak self] event in
            if let self, let window, window.isKeyWindow {
                let wasHovering = hoveredLinkRange != nil
                updateLinkHover(at: window.mouseLocationOutsideOfEventStream, modifiers: event.modifierFlags)
                if hoveredLinkRange != nil {
                    NSCursor.pointingHand.set()
                } else if wasHovering {
                    NSCursor.iBeam.set()
                }
            }
            return event
        }
    }

    func stopObservingModifiers() {
        modifierMonitor.map(NSEvent.removeMonitor)
        modifierMonitor = nil
    }

    func scheduleLineReveal(_ reveal: DiffLineReveal?) {
        guard let reveal, reveal.id != lastLineRevealID else { return }
        lastLineRevealID = reveal.id
        pendingLineReveal = reveal
        needsLayout = true
    }

    /// Async: the other side of a side-by-side diff lays out after this one and would scroll both back, and `onRevealed` sets @State, which is illegal inside a SwiftUI update pass.
    func applyPendingLineReveal() {
        guard let reveal = pendingLineReveal else { return }
        pendingLineReveal = nil
        DispatchQueue.main.async { [self] in
            show(reveal)
            reveal.onRevealed()
        }
    }

    private func show(_ reveal: DiffLineReveal) {
        guard let row = viewportLineLocations.first(where: { $0.sourceLine == reveal.line }) else { return }
        if let name = DiffLogicalLine(at: row.characterRange.location, in: self).flatMap({ range(of: reveal.name, in: $0) }) {
            textView.setSelectedRange(name)
            revealText(in: name)
        } else {
            revealText(in: row.characterRange)
        }
    }

    private func range(of name: String, in line: DiffLogicalLine) -> NSRange? {
        findName(spans: line.spans, name: name).map {
            line.characterRange(of: NSRange(location: Int($0.start), length: Int($0.length)))
        }
    }
}
