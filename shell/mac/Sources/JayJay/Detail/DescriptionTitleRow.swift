import SwiftUI

/// The header's first row: the title, the expansion toggle, and the diff actions while expanded.
struct DescriptionTitleRow<Title: View, Actions: View>: View {
    let expanded: Bool
    let onToggleExpansion: () -> Void
    @ViewBuilder let title: () -> Title
    @ViewBuilder let actions: () -> Actions

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            title()
            DescriptionExpansionToggle(expanded: expanded, action: onToggleExpansion)
            if expanded {
                Spacer(minLength: 8)
                actions()
            }
        }
        .padding(.vertical, 6)
        .frame(maxWidth: .infinity, minHeight: PaneLayout.headerHeight, alignment: .leading)
        // A pane short on height offers the row less than a wrapped title needs, and the frame would take it.
        .fixedSize(horizontal: false, vertical: true)
    }
}
