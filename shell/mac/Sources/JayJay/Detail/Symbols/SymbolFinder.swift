import AppKit
import JayJayCore
import JayJayDiffUI
import SwiftUI

/// Answers a ⌘-click on a name: goes straight to its only definition when the diff shows it, and lists what it found otherwise.
@MainActor
final class SymbolFinder {
    struct Actions {
        let shownPaths: [String]
        let onJump: (SymbolLocation) -> Void
        var onOpenInEditor: ((SymbolLocation) -> Void)?
    }

    private static let panelDelay: Duration = .milliseconds(400)

    private let panel = PickerPanel()
    private var task: Task<Void, Never>?
    private var delayedPanel: Task<Void, any Error>?

    init() {
        panel.onDismiss = { [weak self] in self?.cancelLookup() }
    }

    func find(_ lookup: SymbolLookup, for click: DiffSymbolClick, settings: AppSettings, actions: Actions) {
        dismiss()
        let delayedPanel = Task {
            try await Task.sleep(for: Self.panelDelay)
            show(lookup, for: click, settings: settings, actions: actions)
        }
        self.delayedPanel = delayedPanel
        task = Task {
            await lookup.load()
            delayedPanel.cancel()
            guard !Task.isCancelled else { return }
            if let target = lookup.jumpTarget(clickedLine: click.line.newLine, shownPaths: actions.shownPaths) {
                panel.dismiss()
                actions.onJump(target)
            } else {
                show(lookup, for: click, settings: settings, actions: actions)
            }
        }
    }

    func dismiss() {
        cancelLookup()
        panel.dismiss()
    }

    private func cancelLookup() {
        delayedPanel?.cancel()
        task?.cancel()
        task = nil
    }

    private func show(_ lookup: SymbolLookup, for click: DiffSymbolClick, settings: AppSettings, actions: Actions) {
        guard let window = click.window, !panel.isVisible else { return }
        let content = SymbolPanelView(lookup: lookup, actions: actions) { [weak self] in self?.dismiss() }
            .appEnvironment(settings)
        panel.show(at: click.screenRect, in: window, size: SymbolPanelView.size, content: content)
    }
}
