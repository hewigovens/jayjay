import Foundation

/// Asks a diff to scroll to a name and select it, once per `id`.
public struct DiffLineReveal {
    public let id: UUID
    public let line: DiffSourceLine
    public let name: String
    public let onRevealed: () -> Void

    public init(id: UUID, line: DiffSourceLine, name: String, onRevealed: @escaping () -> Void) {
        self.id = id
        self.line = line
        self.name = name
        self.onRevealed = onRevealed
    }
}
