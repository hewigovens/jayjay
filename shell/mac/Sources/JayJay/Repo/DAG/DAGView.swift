import AppKit
import JayJayCore
import SwiftUI
import UniformTypeIdentifiers

struct DAGView: View {
    let repo: JayJayRepo?
    let entries: [GraphEntry]
    let layout: DAGLayout
    let capabilities: DAGSelectionCapabilities
    let graphGeneration: UInt64
    let selectedId: String?
    let selectedIds: [String]
    let compareFromId: String?
    let actions: (any DAGActions & BookmarkActions & TagActions)?
    var onRequest: ((DAGRequest) -> Void)?
    @Binding var activePane: ActivePane
    var revealRequest: DAGRevealRequest?
    var trunkName = "trunk"
    var prHostName: String?
    var uploadTitle: String?
    var gerritUpdateTitle: String?
    var conflictedBookmarkNames: Set<String> = []
    var remoteTagNames: Set<String> = []
    var workspacesByName: [String: WorkspaceInfo] = [:]
    var refreshMode: RefreshMode = .refresh
    var bisect: BisectState?
    var selectionGraph: DagSelectionGraph?

    @State var rowFrameCache = DAGRowFrameCache()
    @State var rebaseDrag = DAGDragSession<DAGRebaseDragState>()
    @State var bookmarkDrag = DAGDragSession<BookmarkDragState>()
    @State private var keyboardReveal: DAGRevealRequest?
    @State private var laneEndBlink = false
    @State private var contextMenuRequest: SelectionContextMenuRequest?
    @Environment(\.colorScheme) private var colorScheme
    @Environment(KeyboardFocus.self) private var keyboardFocus: KeyboardFocus?
    @Environment(MoveToChangeCoordinator.self) private var moveCoordinator: MoveToChangeCoordinator?

    init(
        repo: JayJayRepo? = nil,
        entries: [GraphEntry],
        layout: DAGLayout,
        capabilities: DAGSelectionCapabilities,
        graphGeneration: UInt64,
        selectedId: String?,
        selectedIds: [String],
        compareFromId: String?,
        actions: (any DAGActions & BookmarkActions & TagActions)?,
        onRequest: ((DAGRequest) -> Void)? = nil,
        activePane: Binding<ActivePane>,
        revealRequest: DAGRevealRequest? = nil,
        trunkName: String = "trunk",
        prHostName: String? = nil,
        uploadTitle: String? = nil,
        gerritUpdateTitle: String? = nil,
        conflictedBookmarkNames: Set<String> = [],
        remoteTagNames: Set<String> = [],
        workspacesByName: [String: WorkspaceInfo] = [:],
        refreshMode: RefreshMode = .refresh,
        bisect: BisectState? = nil,
        selectionGraph: DagSelectionGraph? = nil
    ) {
        self.repo = repo
        self.entries = entries
        self.layout = layout
        self.capabilities = capabilities
        self.graphGeneration = graphGeneration
        self.selectedId = selectedId
        self.selectedIds = selectedIds
        self.compareFromId = compareFromId
        self.actions = actions
        self.onRequest = onRequest
        _activePane = activePane
        self.revealRequest = revealRequest
        self.trunkName = trunkName
        self.prHostName = prHostName
        self.uploadTitle = uploadTitle
        self.gerritUpdateTitle = gerritUpdateTitle
        self.conflictedBookmarkNames = conflictedBookmarkNames
        self.remoteTagNames = remoteTagNames
        self.workspacesByName = workspacesByName
        self.refreshMode = refreshMode
        self.bisect = bisect
        self.selectionGraph = selectionGraph
    }

    var body: some View {
        let viewModel = DAGViewModel(
            entries: entries,
            selectedId: selectedId,
            selectedIds: selectedIds,
            compareFromId: compareFromId,
            rebaseDrag: rebaseDrag.state,
            bookmarkDrag: bookmarkDrag.state,
            moveDrag: moveCoordinator?.dragState,
            colorScheme: colorScheme,
            layout: layout,
            capabilities: capabilities,
            isActivePane: activePane == .dag,
            bisect: bisect.map(BisectDAGState.init),
            selectionGraph: selectionGraph,
            laneEndBlink: laneEndBlink
        )
        Group {
            if viewModel.isEmpty {
                ContentUnavailableView(
                    Localized.Repo.noChangesMatched,
                    systemImage: "line.3.horizontal.decrease.circle",
                    description: Text(Localized.Repo.tryABroaderRevsetOrRefresh)
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 0) {
                            ForEach(Array(entries.enumerated()), id: \.element.change.selectionRevision) { index, entry in
                                let rowId = entry.change.selectionRevision
                                let rowViewModel = viewModel.rowViewModel(
                                    for: entry,
                                    index: index,
                                    rebasePreviewText: rebasePreviewText(for: entry.change),
                                    bookmarkPreviewText: bookmarkPreviewText(for: entry.change)
                                )
                                DAGRow(
                                    repo: repo,
                                    viewModel: rowViewModel,
                                    actions: actions,
                                    onRequest: onRequest,
                                    trunkName: trunkName,
                                    prHostName: prHostName,
                                    conflictedBookmarkNames: conflictedBookmarkNames,
                                    remoteTagNames: remoteTagNames,
                                    workspacesByName: workspacesByName,
                                    refreshMode: refreshMode,
                                    onBookmarkDragChanged: { name, sourceCommitId, value in
                                        handleBookmarkDragChanged(
                                            name: name,
                                            sourceCommitId: sourceCommitId,
                                            value: value
                                        )
                                    },
                                    onBookmarkDragEnded: { name, value in
                                        handleBookmarkDragEnded(name: name, value: value)
                                    }
                                )
                                .background(rebaseFrameReader(for: entry.change.commitId.id))
                                .id(rowId)
                                .accessibilityElement(children: .combine)
                                .accessibilityIdentifier(AID.DAG.row(String(rowId.prefix(12))))
                                .accessibilityAddTraits(
                                    rowViewModel.isSelectionHighlighted ? .isSelected : []
                                )
                                .contentShape(Rectangle())
                                .selectionContextMenu(for: rowId, request: $contextMenuRequest) {
                                    rowContextMenu(entry: entry, viewModel: viewModel)
                                }
                                .simultaneousGesture(rebaseGesture(for: entry, layout: viewModel.layout))
                                .onDrop(
                                    of: [UTType.jayjayMoveToChange],
                                    delegate: MoveToChangeDropDelegate(
                                        coordinator: moveCoordinator,
                                        change: entry.change
                                    )
                                )
                            }
                            if actions?.canLoadMore == true {
                                Button {
                                    actions?.loadMore()
                                } label: {
                                    HStack {
                                        Spacer()
                                        Label(Localized.Repo.loadMoreTitle, systemImage: "arrow.down.circle")
                                            .jayjayFont(12, weight: .medium)
                                            .foregroundStyle(.secondary)
                                        Spacer()
                                    }
                                    .padding(.vertical, 8)
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .padding(.vertical, 6)
                    }
                    .scrollIndicators(.never)
                    .coordinateSpace(name: DAGRebaseCoordinateSpace.name)
                    .background(
                        LinearGradient(
                            colors: [Color.primary.opacity(colorScheme == .dark ? 0.03 : 0.015), .clear],
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                    )
                    .overlay(alignment: .topLeading) { rebaseDragOverlay }
                    .overlay(alignment: .topLeading) { bookmarkDragOverlay }
                    .onPreferenceChange(DAGRebaseRowFramePreferenceKey.self) { rowFrameCache.frames = $0 }
                    .onChange(of: revealRequest?.id) { _, _ in
                        guard let changeId = revealRequest?.changeId else { return }
                        let scrollId = viewModel.scrollId(for: changeId)
                        withAnimation(.easeInOut(duration: 0.2)) {
                            proxy.scrollTo(scrollId, anchor: .center)
                        }
                    }
                    .onChange(of: keyboardReveal?.id) { _, _ in
                        guard let changeId = keyboardReveal?.changeId else { return }
                        proxy.scrollTo(viewModel.scrollId(for: changeId), anchor: nil)
                    }
                }
            }
        }
        .background(
            KeyDownMonitor(
                isActive: { activePane == .dag && keyboardFocus?.control == nil },
                swallowsUnhandledKeys: true,
                onKeyDown: { event in handleKeyDown(event) }
            )
            .frame(width: 0, height: 0)
            .allowsHitTesting(false)
        )
        .onChange(of: graphGeneration) { _, _ in
            contextMenuRequest = nil
            if viewModel.shouldCancelRebaseDrag(for: rebaseDrag.state?.hoveredCommitId) {
                rebaseDrag.end()
            }
            bookmarkDrag.end()
            moveCoordinator?.handleGraphChange(entries: entries)
        }
    }

    /// Bookmark drags can begin and end within one SwiftUI update, so row targets must exist before the gesture starts.
    private func rebaseFrameReader(for commitId: String) -> some View {
        GeometryReader { geo in
            Color.clear.preference(
                key: DAGRebaseRowFramePreferenceKey.self,
                value: [commitId: geo.frame(in: .named(DAGRebaseCoordinateSpace.name))]
            )
        }
    }

    private func handleKeyDown(_ event: NSEvent) -> Bool {
        handleBookmarkKeyDown(event) || handleRebaseKeyDown(event) || handleContextMenuKeyDown(event)
            || handleSelectionKeyDown(event)
    }

    private func handleBookmarkKeyDown(_ event: NSEvent) -> Bool {
        guard let drag = bookmarkDrag.state, drag.phase != .pressing else { return false }
        switch event.keyCode {
            case KeyCode.escape:
                bookmarkDrag.end()
                return true
            case KeyCode.returnKey, KeyCode.keypadEnter:
                confirmBookmarkDrop()
                return true
            default:
                return false
        }
    }

    private var navigationViewModel: DAGViewModel {
        DAGViewModel(
            entries: entries,
            selectedId: selectedId,
            selectedIds: selectedIds,
            compareFromId: compareFromId,
            rebaseDrag: rebaseDrag.state,
            bookmarkDrag: bookmarkDrag.state,
            colorScheme: colorScheme,
            layout: layout,
            capabilities: capabilities,
            selectionGraph: selectionGraph
        )
    }

    private func selectFromKeyboard(_ changeId: String?) {
        guard let changeId else {
            if selectedId != nil {
                blinkLaneEnd()
            }
            return
        }
        actions?.select(changeId: changeId, coalescing: true)
        keyboardReveal = DAGRevealRequest(changeId: changeId)
    }

    private func blinkLaneEnd() {
        withAnimation(.easeOut(duration: 0.08)) { laneEndBlink = true }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) {
            withAnimation(.easeIn(duration: 0.2)) { laneEndBlink = false }
        }
    }

    private func handleContextMenuKeyDown(_ event: NSEvent) -> Bool {
        guard event.opensSelectionContextMenu, let selectedId, keyboardFocus?.isSuspended != true,
              rebaseDrag.state == nil, bookmarkDrag.state == nil,
              entries.contains(where: { $0.change.selectionRevision == selectedId })
        else { return false }
        contextMenuRequest = SelectionContextMenuRequest(target: selectedId)
        keyboardReveal = DAGRevealRequest(changeId: selectedId)
        return true
    }

    private func handleRebaseKeyDown(_ event: NSEvent) -> Bool {
        guard let drag = rebaseDrag.state, drag.phase != .pressing else { return false }
        switch event.keyCode {
            case KeyCode.escape:
                rebaseDrag.end()
                return true
            case KeyCode.returnKey, KeyCode.keypadEnter:
                confirmRebaseDrop()
                return true
            default:
                return false
        }
    }

    private func handleSelectionKeyDown(_ event: NSEvent) -> Bool {
        if event.keyCode == KeyCode.escape, selectedIds.count > 1 {
            actions?.select(changeId: selectedId)
            return true
        }
        if AppShortcut.abandon.matches(event), keyboardFocus?.isSuspended != true,
           rebaseDrag.state == nil, bookmarkDrag.state == nil
        {
            let selection = navigationViewModel
            if selection.hasMultipleSelection {
                if selection.canAbandonSelection {
                    onRequest?(.abandonSelection(revisions: selection.selectedRevisions))
                    return true
                }
            } else if let selectedId,
                      entries.contains(where: { $0.change.selectionRevision == selectedId && !$0.change.isImmutable })
            {
                onRequest?(.abandon(rev: selectedId))
                return true
            }
        }
        switch event.horizontalNavigationKeyCode {
            case KeyCode.rightArrow:
                selectFromKeyboard(navigationViewModel.selectedChangeId(acrossLanesRightward: true))
                return true
            case KeyCode.leftArrow:
                selectFromKeyboard(navigationViewModel.selectedChangeId(acrossLanesRightward: false))
                return true
            default:
                break
        }
        let isCtrl = event.modifierFlags.intersection(.deviceIndependentFlagsMask) == .control
        guard let delta = DAGViewModel.selectionDelta(
            keyCode: event.keyCode,
            charactersIgnoringModifiers: event.charactersIgnoringModifiers,
            controlPressed: isCtrl
        ) else { return false }
        selectFromKeyboard(navigationViewModel.selectedChangeId(afterMovingBy: delta))
        return true
    }

    /// Short commit id + first description line, to tell apart sibling versions of a divergent change in the compare submenu.
    static func divergentSiblingLabel(_ change: ChangeInfo) -> String {
        let shortCommit = String(change.commitId.id.prefix(8))
        let firstLine = change.description
            .split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false)
            .first
            .map(String.init)?
            .trimmingCharacters(in: .whitespaces) ?? ""
        return firstLine.isEmpty ? shortCommit : "\(shortCommit) — \(firstLine)"
    }
}
