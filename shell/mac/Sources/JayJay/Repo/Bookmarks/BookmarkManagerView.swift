import JayJayCore
import SwiftUI

struct BookmarkManagerView: View {
    let bookmarks: [BookmarkInfo]
    let actions: (any BookmarkActions)?
    let prHostName: String?
    let onFilter: (BookmarkFilterTarget) -> Void
    let onDiffBookmark: (BookmarkDiffRequest) -> Void
    let onDismiss: () -> Void

    @FocusState private var isListFocused: Bool
    @State private var filter = ""
    @State private var showDeleted = false
    @State private var expanded = [BookmarkSection: Set<String>]()
    @State private var collapsedMatches = [BookmarkSection: Set<String>]()
    @State private var remoteExpanded = true
    @State private var searching = false
    @Environment(AppSettings.self) private var settings
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var toggled: Binding<[BookmarkSection: Set<String>]> {
        filter.isEmpty ? $expanded : $collapsedMatches
    }

    private var filteredBookmarks: [BookmarkInfo] {
        bookmarks
            .filter { showDeleted || !$0.isDeleted }
            .filter { filter.isEmpty || $0.name.localizedCaseInsensitiveContains(filter) }
            .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    private var activeCount: Int {
        bookmarks.filter { !$0.isDeleted }.count
    }

    private var deletedCount: Int {
        bookmarks.filter(\.isDeleted).count
    }

    private var conflictedCount: Int {
        bookmarks.filter(\.isConflicted).count
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            bookmarkList
                .focused($isListFocused)
            Divider()
            footer
        }
        .frame(width: 600, height: 480)
        .onAppear { DispatchQueue.main.async { isListFocused = true } }
        .onExitCommand { searching ? toggleSearch() : onDismiss() }
        .onChange(of: filter) { collapsedMatches.removeAll() }
    }

    // MARK: - Header

    private var header: some View {
        let tree = settings.treeBookmarkList
        return HStack(spacing: 12) {
            Label(Localized.Menu.bookmarkManager, systemImage: "bookmark.fill")
                .jayjayFont(15, weight: .semibold)
                .accessibilityIdentifier(AID.Panel.bookmarkManager)
            Spacer()
            Button { settings.treeBookmarkList.toggle() } label: {
                Image(systemName: tree ? "list.bullet.indent" : "list.bullet")
                    .foregroundStyle(tree ? Color.accentColor : .secondary)
                    .jayjayFont(14)
            }
            .iconButtonStyle()
            .help(tree ? Localized.Bookmarks.flat : Localized.Bookmarks.tree)
            .accessibilityLabel(Localized.Bookmarks.viewMode)
            .accessibilityValue(tree ? Localized.Bookmarks.tree : Localized.Bookmarks.flat)
            .accessibilityIdentifier("bookmark-view-mode")
            if searching {
                FilterField(
                    text: $filter,
                    placeholder: Localized.Repo.filterBookmarks,
                    accessibilityIdentifier: "bookmark-filter",
                    onSubmit: {},
                    onCancel: toggleSearch
                )
                .frame(width: 180)
                .transition(.scale(scale: 0.1, anchor: .trailing).combined(with: .opacity))
            }
            Button(action: toggleSearch) {
                Image(systemName: searching ? "xmark" : "magnifyingglass")
                    .foregroundStyle(searching ? Color.accentColor : .secondary)
                    .jayjayFont(14)
            }
            .iconButtonStyle()
            .help(searching ? Localized.Common.close : Localized.Repo.filterBookmarks)
            .accessibilityLabel(searching ? Localized.Common.close : Localized.Repo.filterBookmarks)
            .accessibilityIdentifier("bookmark-search")
            .keyboardShortcut("f", modifiers: .command)
        }
        .padding(.horizontal, 16)
        .frame(height: 48)
    }

    private func toggleSearch() {
        if searching { filter = "" }
        withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.18)) {
            searching.toggle()
        }
    }

    // MARK: - Footer

    private var footer: some View {
        HStack(spacing: 16) {
            HStack(spacing: 6) {
                Text(Localized.Bookmarks.activeCount(count: activeCount))
                if deletedCount > 0 {
                    Text("·")
                    Text(Localized.Repo.deletedCount(count: deletedCount))
                }
            }
            .foregroundStyle(.secondary)
            if conflictedCount > 0 {
                Text(Localized.Repo.conflictedCount(count: conflictedCount))
                    .foregroundStyle(.orange)
            }
            Spacer()
            Toggle(Localized.Repo.showDeleted, isOn: $showDeleted)
                .toggleStyle(.checkbox)
            Button(Localized.Repo.done, action: onDismiss)
        }
        .jayjayFont(12)
        .padding(.horizontal, 16)
        .frame(height: 48)
    }

    // MARK: - List

    // Plain List insets both section headers and row separators on macOS.
    private static let listInset: CGFloat = 8

    private var bookmarkList: some View {
        let sections = Dictionary(grouping: filteredBookmarks, by: BookmarkSection.init)
        return List {
            ForEach(BookmarkSection.allCases, id: \.self) { section in
                if let visible = sections[section] {
                    Section {
                        if section != .remote || remoteExpanded || !filter.isEmpty {
                            sectionRows(visible, section: section)
                        }
                    } header: {
                        sectionHeader(section, count: visible.count)
                    }
                }
            }
        }
        .listStyle(.plain)
    }

    @ViewBuilder
    private func sectionHeader(_ section: BookmarkSection, count: Int) -> some View {
        let collapsible = section == .remote && filter.isEmpty
        let label = HStack(spacing: 6) {
            Text(section.title)
                .jayjayFont(12, weight: .semibold)
                .foregroundStyle(.primary)
            Text(count.formatted())
                .jayjayFont(11, weight: .medium)
                .padding(.horizontal, 5)
                .frame(minWidth: 18, minHeight: 16)
                .background(.primary.opacity(0.08), in: Capsule())
            Spacer()
            if collapsible {
                Image(systemName: remoteExpanded ? "chevron.down" : "chevron.right")
                    .font(.caption)
            }
        }
        .padding(.horizontal, 16)
        .frame(height: 28)
        .background(.primary.opacity(0.06))
        .contentShape(Rectangle())

        Group {
            if collapsible {
                Button { remoteExpanded.toggle() } label: { label }
                    .buttonStyle(.plain)
                    .accessibilityIdentifier("bookmark-remote")
            } else {
                label
            }
        }
        .padding(.horizontal, -Self.listInset)
        .padding(.vertical, -4)
    }

    @ViewBuilder
    private func sectionRows(_ visible: [BookmarkInfo], section: BookmarkSection) -> some View {
        if settings.treeBookmarkList {
            let rows = bookmarkTreeRows(
                names: visible.map(\.name),
                toggled: Array(toggled.wrappedValue[section, default: []]), searching: !filter.isEmpty
            )
            // SwiftUI List shares row identities across sections that can contain the same prefix.
            let scopedRows = rows.map { (id: "\(section):\($0.treeID)", row: $0) }
            ForEach(scopedRows, id: \.id) { _, row in
                ZStack(alignment: .leading) {
                    if let index = row.bookmarkIndex {
                        bookmarkRow(visible[Int(index)], name: row.name)
                    } else {
                        groupButton(row, section: section)
                    }
                }
                .padding(.leading, row.indentation)
                .alignmentGuide(.listRowSeparatorLeading) { _ in -Self.listInset }
            }
        } else {
            ForEach(visible, id: \.name) { bookmark in
                bookmarkRow(bookmark, name: bookmark.name)
                    .alignmentGuide(.listRowSeparatorLeading) { _ in -Self.listInset }
            }
        }
    }

    private func bookmarkRow(_ bookmark: BookmarkInfo, name: String) -> some View {
        BookmarkManagerRow(bookmark: bookmark, displayName: name, prHostName: prHostName, actions: self)
    }

    private func groupButton(_ row: BookmarkTreeRow, section: BookmarkSection) -> some View {
        Button {
            toggled.wrappedValue[section, default: []].formSymmetricDifference([row.path])
        } label: {
            HStack(spacing: 6) {
                Image(systemName: row.expanded ? "chevron.down" : "chevron.right")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .frame(width: 12)
                Image(systemName: "folder.fill").foregroundStyle(.tint)
                Text(row.name).lineLimit(1)
                Text(row.count.formatted()).foregroundStyle(.secondary)
                Spacer()
            }
            .padding(.vertical, 4)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("bookmark-group-\(section)-\(row.path)")
        .accessibilityLabel(row.path)
        .accessibilityValue(row.count.formatted())
    }
}

private enum BookmarkSection: CaseIterable {
    case tracked, local, remote, deleted

    init(_ bookmark: BookmarkInfo) {
        if bookmark.isDeleted {
            self = .deleted
        } else if !bookmark.hasLocalTarget {
            self = .remote
        } else {
            self = bookmark.isTrackingRemote ? .tracked : .local
        }
    }

    var title: String {
        switch self {
            case .tracked: Localized.Repo.tracked
            case .local: Localized.Repo.localOnly
            case .remote: Localized.Repo.remoteOnly
            case .deleted: Localized.Bookmarks.deletedSection
        }
    }
}

private extension BookmarkTreeRow {
    var treeID: String { (bookmarkIndex == nil ? "group:" : "bookmark:") + path }
    var indentation: CGFloat { CGFloat(min(depth, 12)) * 18 }
}

extension BookmarkManagerView: BookmarkManagerRowActions {
    func filterBookmark(_ bookmark: BookmarkInfo) {
        guard let target = bookmarkFilterTargets(bookmarks: [bookmark]).first else { return }
        onFilter(target)
    }

    func diffBookmark(_ bookmark: BookmarkInfo) {
        onDiffBookmark(BookmarkDiffRequest(
            base: trunkEndpoint(),
            head: bookmarkEndpointForInfo(bookmark: bookmark),
            headChangeId: bookmark.changeId.id
        ))
    }

    func deleteBookmark(_ bookmark: BookmarkInfo) {
        actions?.deleteBookmark(name: bookmark.name)
    }

    func forgetBookmark(_ bookmark: BookmarkInfo) {
        actions?.forgetBookmark(name: bookmark.name)
    }

    func pushBookmark(_ bookmark: BookmarkInfo) {
        actions?.gitPush(bookmark: bookmark.name)
    }

    func resolveBookmarkConflict(_ bookmark: BookmarkInfo) {
        actions?.moveBookmark(name: bookmark.name, toRev: "@")
    }

    func openPullRequest(for bookmark: BookmarkInfo) {
        actions?.openPR(bookmark: bookmark.name)
    }

    func trackBookmark(_ bookmark: BookmarkInfo, remote: String) {
        actions?.trackBookmark(name: bookmark.name, remote: remote)
    }
}
