import Foundation

extension ImageDiffMode: CaseIterable {
    public static let allCases = imageDiffModes()

    public init(storedID: String) {
        self = Self.allCases.first { $0.storedID == storedID } ?? .sideBySide
    }

    public var storedID: String {
        imageDiffModeId(mode: self)
    }

    public var label: String {
        _ = Localized.locale
        return imageDiffModeLabel(mode: self)
    }
}
