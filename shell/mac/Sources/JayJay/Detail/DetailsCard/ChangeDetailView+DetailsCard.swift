import JayJayCore
import SwiftUI

extension ChangeDetailView {
    func detailsCard(_ description: DescriptionLayout) -> some View {
        let info = detail.info
        return DetailsCardLayout(scale: typography.detailsScale, isCard: description.cardBesideText) {
            if description.cardBesideText {
                RoundedRectangle(cornerRadius: 14)
                    .fill(Color.primary.opacity(0.03))
                    .strokeBorder(.separator)
                    .layoutValue(key: DetailsCardLayout.Role.self, value: .frame)
            }
            person(info.author)
                .layoutValue(key: DetailsCardLayout.Role.self, value: .person)
            if let coAuthor = info.coAuthors.first {
                HStack(spacing: 6) {
                    person(coAuthor)
                    MoreValuesMenu(values: info.coAuthors.dropFirst().map(\.identity))
                }
                .layoutValue(key: DetailsCardLayout.Role.self, value: .person)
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
            references
            ViewThatFits(in: .horizontal) {
                diffActions()
                diffActions(showsTitles: false)
            }
            .layoutValue(key: DetailsCardLayout.Role.self, value: .actions)
        }
        .lineLimit(1)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AID.Detail.detailsCard)
    }

    @ViewBuilder private var references: some View {
        let info = detail.info
        let bookmarks = changeBookmarksConflictedFirst(change: info, conflicted: Array(conflictedBookmarkNames))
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
                tagChip(tag, showsIcon: false)
                MoreValuesMenu(values: Array(info.tags.dropFirst()))
            }
        }
    }

    private func person(_ person: CommitAuthor) -> some View {
        DetailsCardRow(label: person == detail.info.author ? Localized.Repo.authorColon : Localized.Repo.coAuthorsColon) {
            avatar(for: person)
        } content: {
            Text(person.displayName)
                .jayjayFont(12)
                .textSelection(.enabled)
                .layoutPriority(1)
            if !person.name.isEmpty, !person.email.isEmpty {
                Text(verbatim: "<\(person.email)>")
                    .jayjayFont(11)
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
            }
        }
        .help(person.tooltip)
    }

    private func bookmarkRow(_ name: String, others: [String]) -> some View {
        DetailsCardRow(label: Localized.Repo.bookmarksColon) {
            Image(systemName: "bookmark")
        } content: {
            bookmarkChip(name)
            CopyIconButton(value: name, help: Localized.Repo.copyBookmarkName)
            MoreValuesMenu(values: others)
        }
    }
}
