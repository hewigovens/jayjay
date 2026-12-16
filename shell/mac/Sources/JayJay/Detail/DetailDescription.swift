import JayJayCore
import SwiftUI

extension ChangeDetailView {
    func descriptionSection() -> some View {
        DetailDescriptionSection(
            change: detail.info,
            expanded: descriptionExpanded,
            expandedHeight: DescriptionHeight.expanded(paneHeight: paneHeight),
            onEdit: { onEditDescription(detailRevision, detail.info.description) }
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

private struct DetailDescriptionSection: View {
    let change: ChangeInfo
    @Binding var expanded: Bool
    let expandedHeight: CGFloat
    let onEdit: () -> Void

    var body: some View {
        if change.description.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            HStack(alignment: .center, spacing: 8) {
                Text(Localized.Repo.noDescription)
                    .jayjayFont(20, weight: .semibold)
                    .foregroundStyle(.tertiary)
                if !change.isWorkingCopy, !change.isImmutable {
                    Button(Localized.Repo.addDescription, systemImage: "pencil", action: onEdit)
                        .buttonStyle(.plain)
                        .keyboardFocusStop(.editDescription, action: onEdit)
                        .accessibilityIdentifier(AID.Detail.editDescription)
                        .jayjayFont(12)
                        .foregroundStyle(.secondary)
                }
                DescriptionExpansionToggle(expanded: expanded) { expanded.toggle() }
            }
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, minHeight: PaneLayout.headerHeight, alignment: .leading)
        } else {
            DescriptionPreview(
                description: change.description,
                collapsedHeight: DescriptionHeight.collapsed,
                expandedHeight: expandedHeight,
                expanded: expanded,
                onEdit: change.isImmutable ? nil : onEdit,
                onToggleExpansion: { expanded.toggle() }
            )
        }
    }
}
