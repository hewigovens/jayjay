import JayJayCore
import SwiftUI

extension ChangeDetailView {
    func descriptionSection() -> some View {
        let layout = descriptionExpanded.wrappedValue ? expandedDescriptionLayout : nil
        return DetailDescriptionSection(
            change: detail.info,
            expanded: descriptionExpanded,
            layout: layout,
            onEdit: { onEditDescription(detailRevision, detail.info.description) },
            details: {
                if let layout {
                    detailsCard(layout)
                }
            }
        )
        .id("\(detailRevision)|\(detail.info.commitId.id)")
    }

    var expandedDescriptionLayout: DescriptionLayout {
        let font = typography.nsFont(12)
        let scale = typography.detailsScale
        let pane = DescriptionPane(
            width: Float(paneSize.width - 2 * PaneLayout.detailInset),
            height: Float(paneSize.height),
            detailsScale: Float(scale),
            cardHeight: Float(DetailsCardLayout(scale: scale, isCard: true).height(cardLines: Int(changeDetailsLineCount(change: detail.info)))),
            characterWidth: Float(font.averageCharacterWidth),
            allowsPanel: !isCompareMode && !paneMode.isDiffEdit
        )
        return descriptionMeasure.layout(of: detail.info.description, font: font, pane: pane)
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
    let layout: DescriptionLayout?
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
                layout: layout,
                onEdit: changeEditsDescriptionInHeader(change: change) ? onEdit : nil,
                onToggleExpansion: { expanded.toggle() },
                details: details
            )
        }
    }
}
