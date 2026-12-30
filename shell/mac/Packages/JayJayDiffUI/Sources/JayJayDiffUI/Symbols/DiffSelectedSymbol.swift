import AppKit

/// The name selected in a diff, or the one the diff was last clicked on.
@MainActor
public struct DiffSelectedSymbol {
    public let name: String
    weak var container: DiffTextContainerView?

    public func find() {
        container?.findSelectedSymbol()
    }

    public func isIn(_ container: DiffTextContainerView) -> Bool {
        self.container === container
    }
}

public extension Notification.Name {
    static let diffSelectedSymbolDidChange = Notification.Name("JayJayDiffSelectedSymbolDidChange")
}
