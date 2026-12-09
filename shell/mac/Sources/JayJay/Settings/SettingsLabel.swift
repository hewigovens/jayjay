import SwiftUI

struct SettingsLabel: View {
    let title: String
    let icon: String
    let iconScale: Image.Scale
    private var item: SettingsItem?

    init(_ title: String, icon: String, iconScale: Image.Scale = .medium) {
        self.title = title
        self.icon = icon
        self.iconScale = iconScale
    }

    init(_ item: SettingsItem, icon: String) {
        self.init(item.title, icon: icon)
        self.item = item
    }

    var body: some View {
        if let item {
            label.settingsAnchor(item)
        } else {
            label
        }
    }

    private var label: some View {
        HStack(spacing: 6) {
            Image(systemName: icon)
                .imageScale(iconScale)
                .frame(width: 16, alignment: .center)
                .foregroundStyle(.secondary)
            Text(title)
        }
    }
}
