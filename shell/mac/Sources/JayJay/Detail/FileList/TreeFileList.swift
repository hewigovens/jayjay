import JayJayCore
import SwiftUI

struct TreeFileList<RowContent: View, FolderMenu: View>: View {
    let filteredDiff: [DiffHunk]
    let treeEntries: [FileTreeEntry]
    let commitId: String
    let selectedPath: String?
    let revealTrigger: UUID?
    @Binding var collapsedDirs: Set<String>
    let fileRowView: (DiffHunk) -> RowContent
    @ViewBuilder let folderMenu: (String) -> FolderMenu

    var body: some View {
        ScrollViewReader { proxy in
            List {
                ForEach(visibleEntries, id: \.rowId) { entry in
                    // A Group of if/else makes every update re-diff the rows, which drops cached row heights and jumps the scroll position.
                    ZStack(alignment: .leading) {
                        if let hunkIdx = entry.hunkIndex, Int(hunkIdx) < filteredDiff.count {
                            let hunk = filteredDiff[Int(hunkIdx)]
                            fileRowView(hunk)
                                .padding(.leading, CGFloat(entry.depth) * 12)
                                .tag(hunk.path)
                        } else {
                            folderRow(entry)
                        }
                    }
                    .listRowInsets(FileRow.listInsets)
                }
            }
            .listStyle(.plain)
            .scrollIndicators(.never)
            .onChange(of: filteredDiff.map(\.path), initial: true) { pruneCollapsedDirs() }
            .revealing(selectedPath, again: revealTrigger, with: proxy)
            .id(commitId)
        }
    }

    private var visibleEntries: [FileTreeEntry] {
        guard !collapsedDirs.isEmpty else { return treeEntries }
        return treeEntries.filter { entry in
            !collapsedDirs.contains(where: { entry.path.hasPrefix("\($0)/") })
        }
    }

    @ViewBuilder
    private func folderRow(_ entry: FileTreeEntry) -> some View {
        let isCollapsed = collapsedDirs.contains(entry.path)
        Button {
            if isCollapsed {
                collapsedDirs.remove(entry.path)
            } else {
                collapsedDirs.insert(entry.path)
            }
        } label: {
            HStack(spacing: 4) {
                Image(systemName: isCollapsed ? "chevron.right" : "chevron.down")
                    .foregroundStyle(.tertiary)
                    .jayjayFont(9)
                    .frame(width: 10)
                Image(systemName: "folder").foregroundStyle(.secondary).jayjayFont(13)
                Text(entry.name).jayjayFont(12, weight: .medium).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
            .padding(.leading, CGFloat(entry.depth) * 12)
        }
        .buttonStyle(.plain)
        .help(entry.path)
        .contextMenu { folderMenu(entry.path) }
    }

    private func pruneCollapsedDirs() {
        // Drop collapsed dirs that no longer exist in the new tree, otherwise a leftover prefix from a previous change can hide files in this one.
        let validDirs = Set(treeEntries.compactMap { $0.hunkIndex == nil ? $0.path : nil })
        collapsedDirs.formIntersection(validDirs)
    }
}

private extension FileTreeEntry {
    /// A directory and a file can share a path; the trailing slash keeps their row ids distinct.
    var rowId: String {
        hunkIndex == nil ? "\(path)/" : path
    }
}
