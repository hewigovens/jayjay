import JayJayCore
import JayJayDiffUI
import SwiftUI

struct DiffEditFileSection: View, DiffGutterSelectionActions {
    let hunk: DiffHunk
    let rev: String
    var commitId: String?
    let repo: JayJayRepo?
    let diffStore: DiffStore
    let heights: StackedDiffHeights
    let selection: DiffEditFileSelectionState
    let stats: FileDiffStats?
    let isCollapsed: Bool
    let isFocused: Bool
    let onToggleCollapse: () -> Void
    let onToggleFile: () -> Void
    let onSelectFile: () -> Void
    let onToggleLine: (Int) -> Void
    let onToggleGroup: ([Int]) -> Void
    let onLoaded: (DiffEditLoadedFile) -> Void

    @State private var collapsedDiff: FileDiff?
    @State var collapsedToFullMap: [Int: Int] = [:]
    @State var changedLines: Set<Int> = []
    @State private var supportsDiffEdit = false
    @State private var isLoading = false
    @State private var loadError: String?
    @State private var loadAttempt = 0
    @State private var measuredHeight: CGFloat?
    @State private var loadedKey: String?
    @State private var contentGeneration: UInt64 = 0

    private static let cardPadding: CGFloat = 14

    private var loadKey: String {
        "\(rev)|\(hunk.path)|\(settings.ignoreWhitespace)"
    }

    @Environment(AppSettings.self) private var settings
    @Environment(\.jayjayTypography) private var typography

    var selectedChangedLines: Set<Int> {
        selection.selectedChangedLines
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            header
            if !isCollapsed {
                content
                    .frame(height: awaitsMeasuredHeight ? heights.height(of: hunk.path, in: heightBasis) : nil)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { heights.record($0, of: hunk.path, in: heightBasis) }
                    .onChange(of: heightBasis) { _, basis in heights.carry(hunk.path, to: basis) }
            }
        }
        .padding(Self.cardPadding)
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(borderColor, lineWidth: isFocused ? 2 : 1)
        )
        .task(id: "\(loadKey)|\(loadAttempt)") {
            await loadDiff()
        }
        .environment(\.diffTypography, typography.diffTypography)
    }

    private var header: some View {
        let selection = headerSelection
        return HStack(alignment: .firstTextBaseline, spacing: 8) {
            FileCollapseToggle(path: hunk.path, isCollapsed: isCollapsed, leadingReach: Self.cardPadding, action: onToggleCollapse)
            if supportsDiffEdit {
                Button(action: onToggleFile) {
                    Image(systemName: selection.state.systemImage)
                        .foregroundStyle(
                            selection.state == .none ? Color.secondary.opacity(0.4) : Color.accentColor
                        )
                        .jayjayFont(14)
                }
                .iconButtonStyle()
            }
            DiffFileTitle(hunk: hunk, stats: stats)
            if supportsDiffEdit, let partialText = selection.partialText {
                Text(partialText)
                    .jayjayFont(10, weight: .semibold)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(Color.accentColor.opacity(0.14), in: Capsule())
            }
            // Toggle lives on the filler, not the whole header, so the path's text selection and checkbox keep their own taps.
            HStack(spacing: 8) {
                Spacer(minLength: 12)
                hintText
            }
            .contentShape(Rectangle())
            .onTapGesture(perform: onToggleCollapse)
        }
    }

    @ViewBuilder
    private var hintText: some View {
        if supportsDiffEdit {
            Text(Localized.Repo.selectFilesOrLinesToEdit)
                .jayjayFont(11)
                .foregroundStyle(.secondary)
        } else {
            Text(Localized.Repo.textEditsNotSupported)
                .jayjayFont(11)
                .foregroundStyle(.secondary)
        }
    }

    private var heightBasis: StackedDiffHeights.Basis {
        .init(commitId: commitId, ignoreWhitespace: settings.ignoreWhitespace, typography: typography)
    }

    private var awaitsMeasuredHeight: Bool {
        measuredHeight == nil && loadError == nil && (loadedKey == nil || collapsedDiff != nil)
    }

    @ViewBuilder
    private var content: some View {
        if isLoading {
            LoadingStatus(label: Localized.Repo.loadingFileDiffEllipsis)
                .frame(maxWidth: .infinity, minHeight: 120)
        } else if let loadError {
            DiffLoadErrorView(message: loadError) { loadAttempt += 1 }
        } else if let collapsedDiff {
            NativeDiffView(
                diff: collapsedDiff,
                gutterActions: supportsDiffEdit
                    ? self
                    : nil,
                contentGeneration: contentGeneration,
                onContentHeightChanged: { height in
                    if abs((measuredHeight ?? 0) - height) > 0.5 {
                        measuredHeight = height
                    }
                }
            )
            .frame(height: measuredHeight ?? collapsedDiff.estimatedCardHeight(typography: typography))
        } else {
            Text(Localized.Repo.noTextualPreviewAvailableForThis)
                .jayjayFont(12)
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, minHeight: 120)
        }
    }

    enum FileSelectionState {
        case none, partial, all

        var systemImage: String {
            switch self {
                case .none: "circle"
                case .partial: "minus.circle.fill"
                case .all: "checkmark.circle.fill"
            }
        }
    }

    private var headerSelection: (state: FileSelectionState, partialText: String?) {
        let changed = changedLines.count
        let selected = selectedChangedLines.count
        if selected == 0 || changed == 0 {
            return (.none, nil)
        }
        if selected == changed {
            return (.all, nil)
        }
        return (.partial, Localized.Repo.linesSelected(selected: selected, total: changed))
    }

    private var borderColor: Color {
        if isFocused {
            return Color.accentColor.opacity(0.7)
        }
        return selectedChangedLines.isEmpty ? Color.primary.opacity(0.08) : Color.accentColor.opacity(0.35)
    }

    private func loadDiff() async {
        guard let repo else { return }
        // Skip only when this exact rev+mode is loaded (LazyVStack re-triggers .task on scroll); a whitespace-mode change must reload so rows, badges, and apply agree.
        let key = loadKey
        if loadedKey == key {
            return
        }

        isLoading = true
        loadError = nil

        // Reuse DiffStore for file content loading (cached if already loaded by DiffSection); the request mode keeps auto-open formats on the processed rows their stats count.
        let cached = await diffStore.loadDiff(
            hunk: hunk, rev: rev, commitId: commitId, repo: repo,
            ignoreWhitespace: settings.ignoreWhitespace,
            projectionMode: projectionDefaultMode(projection: hunk.projection)
        )
        if let error = cached?.loadError {
            guard !Task.isCancelled, loadKey == key else { return }
            supportsDiffEdit = false
            changedLines = []
            collapsedDiff = nil
            loadedKey = nil
            loadError = error
            isLoading = false
            return
        }
        let loaded = await DiffEditLoadedFile.make(
            hunk: hunk, oldContent: cached?.content.oldContent, newContent: cached?.content.newContent,
            ignoreWhitespace: settings.ignoreWhitespace
        )
        // The detached work outlives .task(id:) cancellation; a superseded mode's result must not install over the replacement's.
        guard !Task.isCancelled, loadKey == key else { return }

        supportsDiffEdit = loaded.supportsDiffEdit
        contentGeneration &+= 1
        changedLines = Set(loaded.file.changedLines.map(Int.init))
        collapsedDiff = loaded.collapsedDiff
        collapsedToFullMap = loaded.collapsedToFull

        isLoading = false
        loadedKey = key
        onLoaded(loaded)
    }
}
