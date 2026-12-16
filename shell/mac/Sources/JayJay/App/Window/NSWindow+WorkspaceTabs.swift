import AppKit

extension NSWindow {
    func represent(repoPath: String) {
        representedURL = repoPath.repositoryLocationURL
        tab.toolTip = repoPath.repositoryLocationLabel
    }

    /// The tab bar's + button. SwiftUI's window controller, next in the responder chain, would open the launch repository a second time.
    override open func newWindowForTab(_ sender: Any?) {
        guard let menu = ScriptingHost.windowManager?.newTabMenu(for: self), let contentView else { return }
        let underButton = NSPoint(x: contentLayoutRect.maxX - menu.size.width - 8, y: contentLayoutRect.maxY)
        menu.popUp(positioning: nil, at: contentView.convert(underButton, from: nil), in: contentView)
    }
}
