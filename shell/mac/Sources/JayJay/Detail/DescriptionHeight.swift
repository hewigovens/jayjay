import Foundation

enum DescriptionHeight {
    static let collapsed: CGFloat = 80

    /// The expanded body still leaves most of the pane to the diff, so its cap follows the pane instead of a fixed size.
    static func expanded(paneHeight: CGFloat) -> CGFloat {
        max(collapsed * 2, paneHeight * 0.4)
    }

    /// A panel covers the diff only while it is read, so its text may take more of the pane than the header's.
    static func panel(paneHeight: CGFloat) -> CGFloat {
        max(expanded(paneHeight: paneHeight), paneHeight * 0.6)
    }

    /// The title, text and details of a panel together, with its bottom edge still in the pane.
    static func panelLimit(paneHeight: CGFloat) -> CGFloat {
        paneHeight - 24
    }
}
