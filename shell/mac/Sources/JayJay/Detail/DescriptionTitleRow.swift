import SwiftUI

/// The header's first row: the title and the expansion toggle.
struct DescriptionTitleRow<Title: View>: View {
    let expanded: Bool
    let onToggleExpansion: () -> Void
    @ViewBuilder let title: () -> Title

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            title()
            DescriptionExpansionToggle(expanded: expanded, action: onToggleExpansion)
        }
        .padding(.vertical, 6)
        .frame(maxWidth: .infinity, minHeight: PaneLayout.headerHeight, alignment: .leading)
        // A pane short on height offers the row less than a wrapped title needs, and the frame would take it.
        .fixedSize(horizontal: false, vertical: true)
    }
}
