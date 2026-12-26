import JayJayCore
import SwiftUI

struct DescriptionPreview<Details: View>: View {
    @Environment(\.jayjayTypography) private var typography
    let description: String
    /// Nil shows the collapsed description.
    let layout: DescriptionLayout?
    let onEdit: (() -> Void)?
    let onToggleExpansion: () -> Void
    @ViewBuilder let details: () -> Details
    @State private var titleHeight: CGFloat = 0

    var body: some View {
        let expanded = layout != nil
        let title = commitSummary(message: description)
        let text = commitBody(message: description)
        VStack(alignment: .leading, spacing: 0) {
            DescriptionTitleRow(expanded: expanded, onToggleExpansion: onToggleExpansion) {
                Text(title)
                    .jayjayFont(20, weight: .semibold)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier(AID.Detail.descriptionTitle)
                if let onEdit {
                    Button(action: onEdit) {
                        HStack(alignment: .firstTextBaseline, spacing: 4) {
                            Image(systemName: "pencil")
                                .jayjayFont(12, weight: .semibold)
                            Text(Localized.Menu.edit).jayjayFont(12)
                        }
                    }
                    .iconButtonStyle()
                    .foregroundStyle(.secondary)
                    .fixedSize()
                    .keyboardFocusStop(.editDescription, action: onEdit)
                    .accessibilityLabel(Localized.Repo.editDescriptionSentence)
                    .help(Localized.Repo.editDescriptionSentence)
                    .accessibilityIdentifier(AID.Detail.editDescription)
                }
            }
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { titleHeight = $0 }
            if !text.isEmpty {
                DescriptionDetailsLayout(layout: layout, maximumHeight: layout?.panelLimit.map { CGFloat($0) - titleHeight - 12 }) {
                    DescriptionBodyPreview(
                        text: text,
                        collapsedHeight: min(80, PaneLayout.fileRowHeight(scale: typography.interfaceScale) - 12),
                        expandedHeight: CGFloat(layout?.bodyHeight ?? 0), expanded: expanded
                    )
                    if expanded {
                        details()
                    }
                }
                .padding(.vertical, 6)
            } else if expanded {
                details().padding(.vertical, 6)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AID.Detail.description)
    }
}
