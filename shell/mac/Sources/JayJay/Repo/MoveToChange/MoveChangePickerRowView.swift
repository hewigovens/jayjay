import JayJayCore
import SwiftUI

struct MoveChangePickerRowView: View {
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.jayjayTypography) private var typography
    @Environment(\.appThemes) private var appThemes

    let change: ChangeInfo
    let conflictedBookmarkNames: Set<String>

    var body: some View {
        let colors = appThemes.colors(for: colorScheme)
        let summary = MoveToChangeDragPolicy.firstDescriptionLine(change.description)
        HStack(spacing: 6) {
            Text(change.changeId.highlighted(
                font: typography.identifierFont,
                prefixColor: colors.changeIdPrefix
            ))
            .fixedSize(horizontal: true, vertical: false)

            if change.isWorkingCopy {
                Text("@")
                    .jayjayFont(10, weight: .semibold)
                    .foregroundStyle(colors.workspace)
                    .padding(.horizontal, 5)
                    .padding(.vertical, 2)
                    .background(colors.workspace.opacity(colorScheme == .dark ? 0.15 : 0.18), in: Capsule())
                    .fixedSize(horizontal: true, vertical: false)
            }

            ForEach(change.bookmarks, id: \.self) { name in
                let conflicted = conflictedBookmarkNames.contains(name)
                HStack(alignment: .firstTextBaseline, spacing: 3) {
                    Image(systemName: conflicted ? "exclamationmark.triangle.fill" : "bookmark")
                        .jayjayFont(10, weight: .semibold)
                        .imageScale(.small)
                        .foregroundStyle(conflicted ? .orange : colors.bookmark)
                    Text(name)
                        .jayjayFont(10, weight: .semibold)
                        .lineLimit(1)
                        .truncationMode(.middle)
                }
                .padding(.horizontal, 5)
                .padding(.vertical, 2)
                .background(
                    conflicted ? Color.orange.opacity(0.18)
                        : colors.bookmark.opacity(colorScheme == .dark ? 0.16 : 0.14),
                    in: Capsule()
                )
                .fixedSize(horizontal: true, vertical: false)
            }

            if summary.isEmpty {
                Text(Localized.Repo.noDescriptionPlaceholder)
                    .jayjayFont(12)
                    .foregroundStyle(.tertiary)
                    .lineLimit(1)
            } else {
                Text(summary)
                    .jayjayFont(12)
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }

            Spacer(minLength: 0)
        }
        .padding(.horizontal, 12)
    }
}
