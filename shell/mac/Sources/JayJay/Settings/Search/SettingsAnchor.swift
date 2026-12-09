import SwiftUI

extension EnvironmentValues {
    @Entry var revealedSettingsItem: SettingsItem?
}

extension View {
    func settingsAnchor(_ item: SettingsItem) -> some View {
        modifier(SettingsAnchor(item: item))
    }
}

private struct SettingsAnchor: ViewModifier {
    let item: SettingsItem
    @Environment(\.revealedSettingsItem) private var revealed

    func body(content: Content) -> some View {
        content
            .id(item)
            .background {
                RoundedRectangle(cornerRadius: 5)
                    .fill(Color.accentColor.opacity(revealed == item ? 0.25 : 0))
                    .padding(.horizontal, -6)
                    .padding(.vertical, -3)
            }
    }
}
