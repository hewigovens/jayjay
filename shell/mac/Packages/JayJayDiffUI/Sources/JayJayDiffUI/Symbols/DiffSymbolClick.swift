import AppKit

/// A request to find a name in a diff, from a ⌘-click or the Go to Definition command.
public struct DiffSymbolClick {
    /// With the type, module or variable written before it.
    public let symbol: String
    /// As written in the diff, without what qualifies it.
    public let name: String
    public let line: DiffSourceLine
    public let screenRect: NSRect
    public weak var window: NSWindow?
}
