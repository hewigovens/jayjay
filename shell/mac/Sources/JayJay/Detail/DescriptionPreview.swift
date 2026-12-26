import JayJayCore
import SwiftUI

struct DescriptionPreview<Actions: View, Details: View>: View {
    @Environment(\.jayjayTypography) private var typography
    let description: String
    let collapsedHeight: CGFloat
    let expandedHeight: CGFloat
    let expanded: Bool
    let onEdit: (() -> Void)?
    let onToggleExpansion: () -> Void
    @ViewBuilder let actions: () -> Actions
    @ViewBuilder let details: () -> Details

    var body: some View {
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
            } actions: {
                actions()
            }
            if !text.isEmpty {
                DescriptionDetailsLayout(typography: typography) {
                    DescriptionBodyPreview(
                        text: text,
                        collapsedHeight: min(collapsedHeight, PaneLayout.fileRowHeight(scale: typography.interfaceScale) - 12),
                        expandedHeight: expandedHeight, expanded: expanded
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
