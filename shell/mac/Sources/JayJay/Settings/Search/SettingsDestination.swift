import Foundation

enum SettingsDestination: Hashable, Identifiable {
    case page(SettingsPage)
    case item(SettingsItem)

    var id: Self {
        self
    }

    var page: SettingsPage {
        switch self {
            case let .page(page): page
            case let .item(item): item.page
        }
    }

    var item: SettingsItem? {
        if case let .item(item) = self { item } else { nil }
    }

    var title: String {
        switch self {
            case let .page(page): page.title
            case let .item(item): item.title
        }
    }

    var accessibilityIdentifier: String {
        switch self {
            case let .page(page): AID.Settings.page(page.rawValue)
            case let .item(item): AID.Settings.searchResult(item.rawValue)
        }
    }

    private var searchText: String {
        switch self {
            case let .page(page): page.title
            case let .item(item): "\(item.title) \(item.page.title)"
        }
    }

    static func matching(_ query: String) -> [Self] {
        let pages = SettingsPage.allCases.map(Self.page)
        let words = query.split(whereSeparator: \.isWhitespace)
        guard !words.isEmpty else { return pages }
        return (pages + SettingsItem.allCases.map(Self.item)).filter { destination in
            words.allSatisfy { destination.searchText.localizedStandardContains($0) }
        }
    }
}
