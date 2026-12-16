import AppKit

final class ClosureMenuItem: NSMenuItem {
    private let handler: @MainActor @Sendable () -> Void

    init(_ title: String, systemImage: String, handler: @escaping @MainActor @Sendable () -> Void) {
        self.handler = handler
        super.init(title: title, action: #selector(run), keyEquivalent: "")
        target = self
        image = NSImage(systemSymbolName: systemImage, accessibilityDescription: nil)
    }

    @available(*, unavailable)
    required init(coder _: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    /// Window changes cannot run inside the menu's event-tracking loop.
    @objc private func run() {
        RunLoop.main.perform(inModes: [.default]) { [handler] in
            MainActor.assumeIsolated { handler() }
        }
    }
}
