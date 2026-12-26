import JayJayCore
import SwiftUI

extension ChangeDetailView {
    func descriptionSection() -> some View {
        DetailDescriptionSection(
            change: detail.info,
            expanded: descriptionExpanded,
            expandedHeight: DescriptionHeight.expanded(paneHeight: paneHeight),
            onEdit: { onEditDescription(detailRevision, detail.info.description) },
            details: { detailsCard }
        )
        .id("\(detailRevision)|\(detail.info.commitId.id)")
    }

    static func canEnterDiffEdit(info: ChangeInfo, isCompareMode: Bool) -> Bool {
        !isCompareMode && !info.hasConflict && !info.isImmutable && !info.isEmpty
    }

    var canEnterDiffEdit: Bool {
        evolution?.isComparing != true && Self.canEnterDiffEdit(info: detail.info, isCompareMode: isCompareMode)
    }
}

private struct DetailDescriptionSection<Details: View>: View {
    let change: ChangeInfo
    @Binding var expanded: Bool
    let expandedHeight: CGFloat
    let onEdit: () -> Void
    @ViewBuilder let details: () -> Details

    var body: some View {
        if change.description.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            DescriptionTitleRow(
                expanded: expanded,
                onToggleExpansion: { expanded.toggle() },
                title: {
                    Text(Localized.Repo.noDescription)
                        .jayjayFont(20, weight: .semibold)
                        .foregroundStyle(.tertiary)
                    if changeEditsDescriptionInHeader(change: change) {
                        Button(Localized.Repo.addDescription, systemImage: "pencil", action: onEdit)
                            .buttonStyle(.plain)
                            .keyboardFocusStop(.editDescription, action: onEdit)
                            .accessibilityIdentifier(AID.Detail.editDescription)
                            .jayjayFont(12)
                            .foregroundStyle(.secondary)
                    }
                }
            )
            if expanded {
                details().padding(.vertical, 6)
            }
        } else {
            DescriptionPreview(
                description: change.description,
                collapsedHeight: DescriptionHeight.collapsed,
                expandedHeight: expandedHeight,
                expanded: expanded,
                onEdit: changeEditsDescriptionInHeader(change: change) ? onEdit : nil,
                onToggleExpansion: { expanded.toggle() },
                details: details
            )
        }
    }
}
