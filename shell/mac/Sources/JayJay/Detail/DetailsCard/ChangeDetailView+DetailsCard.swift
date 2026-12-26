import JayJayCore
import SwiftUI

extension ChangeDetailView {
    var detailsCard: some View {
        let info = detail.info
        let layout = DetailsCardLayout(scale: typography.detailsScale)
        let bookmarks = cardBookmarks
        return layout {
            person(info.author)
            if let coAuthor = info.coAuthors.first {
                HStack(spacing: 6) {
                    person(coAuthor)
                    MoreValuesMenu(values: info.coAuthors.dropFirst().map(\.identity))
                }
            }
            DetailsCardRow(label: Localized.Repo.dateColon) {
                Image(systemName: "clock")
            } content: {
                Text(changeDate)
                    .jayjayFont(11)
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
            }
            if let visibleDiffStats {
                diffStatsView(visibleDiffStats)
                    .fixedSize()
                    .layoutValue(key: DetailsCardLayout.Role.self, value: .summary)
            }
            DetailsCardRow(label: Localized.Repo.changeColon) {
                Image(systemName: "circle")
            } content: {
                changeIdentifier(\.id)
            }
            .layoutValue(key: DetailsCardLayout.Role.self, value: .leading)
            DetailsCardRow(label: Localized.Repo.commitColon) {
                Image("change.commit").resizable().scaledToFit()
            } content: {
                commitIdentifier(\.id)
            }
            if let parent = info.parents.first {
                DetailsCardRow(label: Localized.Repo.parentsColon) {
                    Image(systemName: "arrow.up")
                } content: {
                    IdentifierText(value: String(parent.prefix(8))).help(parent)
                    MoreValuesMenu(values: Array(info.parents.dropFirst()))
                }
            }
            if let bookmark = bookmarks.first {
                bookmarkRow(bookmark, others: Array(bookmarks.dropFirst()))
            }
            if let tag = info.tags.first {
                DetailsCardRow(label: Localized.Repo.tagsColon) {
                    Image(systemName: "tag")
                } content: {
                    refName(tag).help(Localized.Repo.tagNamed(name: tag))
                    MoreValuesMenu(values: Array(info.tags.dropFirst()))
                }
            }
        }
        .lineLimit(1)
        .background {
            GeometryReader { geometry in
                if layout.isColumn(width: geometry.size.width) {
                    RoundedRectangle(cornerRadius: 14)
                        .fill(Color.primary.opacity(0.03))
                        .strokeBorder(.separator)
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AID.Detail.detailsCard)
    }

    /// A conflicted bookmark leads so the cap never hides it.
    private var cardBookmarks: [String] {
        let conflicted = detail.info.bookmarks.filter(conflictedBookmarkNames.contains)
        return conflicted + detail.info.bookmarks.filter { !conflictedBookmarkNames.contains($0) }
    }

    private func person(_ person: CommitAuthor) -> some View {
        DetailsCardRow(label: person == detail.info.author ? Localized.Repo.authorColon : Localized.Repo.coAuthorsColon) {
            avatar(for: person)
        } content: {
            Text(person.name)
                .jayjayFont(12)
                .textSelection(.enabled)
                .layoutPriority(1)
            if !person.email.isEmpty {
                Text(verbatim: "<\(person.email)>")
                    .jayjayFont(11)
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
            }
        }
        .help(person.identity)
    }

    private func bookmarkRow(_ name: String, others: [String]) -> some View {
        let conflicted = conflictedBookmarkNames.contains(name)
        return DetailsCardRow(label: Localized.Repo.bookmarksColon) {
            Image(systemName: conflicted ? "exclamationmark.triangle.fill" : "bookmark")
                .foregroundStyle(conflicted ? AnyShapeStyle(.orange) : AnyShapeStyle(.secondary))
        } content: {
            refName(name)
                .help(conflicted ? Localized.Repo.conflictedBookmarkNamed(name: name) : Localized.Repo.bookmarkNamed(name: name))
            CopyIconButton(value: name, help: Localized.Repo.copyBookmarkName)
            MoreValuesMenu(values: others)
        }
    }

    private func refName(_ name: String) -> some View {
        Text(name)
            .jayjayFont(11, design: .monospaced)
            .truncationMode(.middle)
            .textSelection(.enabled)
    }
}
