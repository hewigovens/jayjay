import JayJayCore
import SwiftUI

struct DescriptionExpansionToggle: View {
    let expanded: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: expanded ? "arrow.down.and.line.horizontal.and.arrow.up" : "arrow.up.and.line.horizontal.and.arrow.down")
                .jayjayFont(12, weight: .semibold)
        }
        .iconButtonStyle()
        .foregroundStyle(.secondary)
        .keyboardFocusStop(.expandDescription, action: action)
        .accessibilityIdentifier(AID.Detail.descriptionExpansion)
        .accessibilityLabel(expanded ? Localized.Repo.collapseDescription : Localized.Repo.expandDescription)
        .help(AppShortcut.toggleDescription.help(expanded ? Localized.Repo.collapseDescription : Localized.Repo.expandDescription))
    }
}
