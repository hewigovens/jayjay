import JayJayCore

/// A line of a file as one side of a diff numbers it.
public enum DiffSourceLine: Hashable {
    /// A removed line, which only the old version has.
    case old(UInt32)
    case new(UInt32)

    init?(style: DiffSpanStyle, identity: DiffViewportLineIdentity) {
        if style == .removed {
            guard let line = identity.oldLine else { return nil }
            self = .old(line)
        } else {
            guard let line = identity.newLine else { return nil }
            self = .new(line)
        }
    }

    public var newLine: UInt32? {
        guard case let .new(line) = self else { return nil }
        return line
    }
}
