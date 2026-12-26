import JayJayCore
import SwiftUI

extension ChangeDetailView {
    func descriptionSection() -> some View {
        DetailDescriptionSection(
            change: detail.info,
            expanded: descriptionExpanded,
            expandedHeight: panelHeaderHeight == nil
                ? DescriptionHeight.expanded(paneHeight: paneSize.height)
                : DescriptionHeight.panel(paneHeight: paneSize.height),
            maximumHeight: panelHeaderHeight == nil ? nil : DescriptionHeight.panelLimit(paneHeight: paneSize.height),
            onEdit: { onEditDescription(detailRevision, detail.info.description) },
            actions: { diffActions },
            details: { detailsCard }
        )
        .id("\(detailRevision)|\(detail.info.commitId.id)")
    }

    var descriptionOverflowsHeader: Bool {
        guard paneSize.width > 0 else { return false }
        let width = paneSize.width - 2 * PaneLayout.detailInset
        let textWidth = DescriptionDetailsLayout(typography: typography).textWidthBesideCard(in: width) ?? width
        let height = descriptionMeasure.bodyHeight(of: detail.info.description, font: typography.nsFont(12), width: textWidth)
        return height > DescriptionHeight.expanded(paneHeight: paneSize.height)
    }

    static func canEnterDiffEdit(info: ChangeInfo, isCompareMode: Bool) -> Bool {
        !isCompareMode && !info.hasConflict && !info.isImmutable && !info.isEmpty
    }

    var canEnterDiffEdit: Bool {
        evolution?.isComparing != true && Self.canEnterDiffEdit(info: detail.info, isCompareMode: isCompareMode)
    }
}

private struct DetailDescriptionSection<Actions: View, Details: View>: View {
    let change: ChangeInfo
    @Binding var expanded: Bool
    let expandedHeight: CGFloat
    let maximumHeight: CGFloat?
    let onEdit: () -> Void
    @ViewBuilder let actions: () -> Actions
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
                    if !change.isWorkingCopy, !change.isImmutable {
                        Button(Localized.Repo.addDescription, systemImage: "pencil", action: onEdit)
                            .buttonStyle(.plain)
                            .keyboardFocusStop(.editDescription, action: onEdit)
                            .accessibilityIdentifier(AID.Detail.editDescription)
                            .jayjayFont(12)
                            .foregroundStyle(.secondary)
                    }
                },
                actions: actions
            )
            if expanded {
                details().padding(.vertical, 6)
            }
        } else {
            DescriptionPreview(
                description: change.description,
                collapsedHeight: DescriptionHeight.collapsed,
                expandedHeight: expandedHeight,
                maximumHeight: maximumHeight,
                expanded: expanded,
                onEdit: change.isImmutable ? nil : onEdit,
                onToggleExpansion: { expanded.toggle() },
                actions: actions,
                details: details
            )
        }
    }
}
