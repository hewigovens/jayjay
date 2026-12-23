import JayJayCore
import JayJayDiffUI
import SwiftUI

struct MergeHunkList: View {
    let highlights: [MergeHunkHighlights]
    let result: String
    let picks: [UInt32: MergeHunkChoice]
    let canRevisePicks: Bool
    @Binding var selectedHunk: UInt32?
    let scroll: MergeScrollCoordinator
    let sideName: (MergeHunkSource) -> String
    let onUseSource: (MergeEditorHunk, MergeHunkChoice) -> Void

    @State private var hunkFrames: [UInt32: CGRect] = [:]
    @State private var viewport: CGRect = .zero
    @State private var isScrolling = false
    @State private var revealTarget: UInt32?

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 12) {
                    ForEach(highlights) { item in
                        let unresolved = picks[item.id] == nil && mergeHunkIsUnresolved(result: result, hunk: item.hunk)
                        MergeHunkCard(
                            highlights: item,
                            isUnresolved: unresolved,
                            pick: picks[item.hunk.index],
                            canRevisePick: canRevisePicks,
                            isSelected: selectedHunk == item.id,
                            sideName: sideName,
                            onSelect: { selectedHunk = item.id },
                            onUseSource: { source in
                                selectedHunk = item.id
                                onUseSource(item.hunk, source)
                            }
                        )
                        .id(item.id)
                        .background {
                            GeometryReader { geometry in
                                Color.clear.preference(
                                    key: MergeHunkFrames.self,
                                    value: [item.id: geometry.frame(in: .named("merge-hunk-content"))]
                                )
                            }
                        }
                    }
                }
                .padding(12)
                .coordinateSpace(name: "merge-hunk-content")
            }
            .onPreferenceChange(MergeHunkFrames.self) { frames in
                hunkFrames = frames
                // Native diff heights settle after the initial reveal; retain its target until the user scrolls.
                if !isScrolling {
                    reveal(using: proxy)
                }
                followVisibleHunk()
            }
            .onScrollGeometryChange(for: CGRect.self) { geometry in
                geometry.visibleRect
            } action: { old, visible in
                viewport = visible
                if old.size != visible.size, !isScrolling {
                    reveal(using: proxy)
                }
                followVisibleHunk()
            }
            .onScrollPhaseChange { _, phase in
                isScrolling = phase != .idle && phase != .animating
                if isScrolling {
                    revealTarget = nil
                }
                followVisibleHunk()
            }
            .onChange(of: scroll.visibleHunk) { _, hunk in
                if !isScrolling, let hunk {
                    revealTarget = hunk
                    reveal(using: proxy)
                }
            }
            .onChange(of: selectedHunk, initial: true) { _, hunk in
                if let hunk {
                    revealTarget = hunk
                    reveal(using: proxy)
                }
            }
        }
        .accessibilityIdentifier(AID.Conflict.editorHunkList)
        .background(Color(nsColor: .textBackgroundColor))
    }

    private func reveal(using proxy: ScrollViewProxy) {
        guard let revealTarget else { return }
        let fits = hunkFrames[revealTarget].map { $0.height <= viewport.height } ?? false
        proxy.scrollTo(revealTarget, anchor: fits ? .center : .top)
    }

    static func nearestHunk(in frames: [UInt32: CGRect], viewport: CGRect) -> UInt32? {
        frames.min {
            let first = max($0.value.minY - viewport.midY, viewport.midY - $0.value.maxY, 0)
            let second = max($1.value.minY - viewport.midY, viewport.midY - $1.value.maxY, 0)
            return first < second
        }?.key
    }

    private func followVisibleHunk() {
        guard isScrolling,
              let hunk = Self.nearestHunk(in: hunkFrames, viewport: viewport),
              hunk != scroll.visibleHunk else { return }
        scroll.didScroll(hunk: hunk)
    }
}

private struct MergeHunkFrames: PreferenceKey {
    static let defaultValue: [UInt32: CGRect] = [:]

    static func reduce(value: inout [UInt32: CGRect], nextValue: () -> [UInt32: CGRect]) {
        value.merge(nextValue(), uniquingKeysWith: { _, new in new })
    }
}

private struct MergeHunkCard: View {
    let highlights: MergeHunkHighlights
    let isUnresolved: Bool
    let pick: MergeHunkChoice?
    let canRevisePick: Bool
    let isSelected: Bool
    let sideName: (MergeHunkSource) -> String
    let onSelect: () -> Void
    let onUseSource: (MergeHunkChoice) -> Void

    @State private var measuredDiffHeight: CGFloat?
    @Environment(\.jayjayTypography) private var typography

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Text(Localized.Merge.conflictNumber(number: Int(highlights.hunk.index) + 1))
                    .jayjayFont(11, weight: .semibold)
                    .accessibilityIdentifier(AID.Conflict.hunkCard(highlights.id))
                    .accessibilityValue(isSelected ? Localized.Merge.selected : "")
                Text(statusTitle)
                    .jayjayFont(10, weight: .medium)
                    .foregroundStyle(isUnresolved ? .orange : .green)
                Spacer()
                if pick != nil, canRevisePick {
                    Button(Localized.Merge.resetHunk) { onUseSource(.reset) }
                        .controlSize(.small)
                        .accessibilityIdentifier(AID.Conflict.hunkUse(highlights.id, "reset"))
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 7)
            Divider()
            HStack(spacing: 12) {
                actionButton(Localized.Merge.useSource(source: sideName(.left)), shortcut: .acceptLeftHunk, source: .left)
                    .accessibilityIdentifier(AID.Conflict.hunkUse(highlights.hunk.index, "left"))
                actionButton(Localized.Merge.useSource(source: sideName(.right)), shortcut: .acceptRightHunk, source: .right)
                    .accessibilityIdentifier(AID.Conflict.hunkUse(highlights.hunk.index, "right"))
                actionButton(Localized.Merge.useSource(source: sideName(.base)), source: .base)
                    .accessibilityIdentifier(AID.Conflict.hunkUse(highlights.hunk.index, "base"))
                if !highlights.hunk.left.isEmpty, !highlights.hunk.right.isEmpty {
                    Menu {
                        orderedChoice(.leftThenRight)
                        orderedChoice(.rightThenLeft)
                    } label: {
                        HStack(spacing: 3) {
                            Text(Localized.Merge.acceptBoth)
                            Image(systemName: "chevron.down")
                                .imageScale(.small)
                                .accessibilityHidden(true)
                        }
                        .jayjayFont(10)
                        .foregroundStyle(.secondary)
                    }
                    .menuStyle(.button)
                    .buttonStyle(.plain)
                    .fixedSize()
                    .accessibilityIdentifier(AID.Conflict.hunkUse(highlights.hunk.index, "both"))
                    .disabled(!canPick(.leftThenRight) && !canPick(.rightThenLeft))
                }
                Spacer()
                HStack(spacing: 8) {
                    Label(sideName(.left), systemImage: "minus")
                    Label(sideName(.right), systemImage: "plus")
                }
                .lineLimit(1)
                .jayjayFont(10, design: .monospaced)
                .foregroundStyle(.tertiary)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            Divider()
            NativeDiffView(
                diff: highlights.unified,
                showsChangeMarkers: true,
                onContentHeightChanged: { height in
                    if abs((measuredDiffHeight ?? 0) - height) > 0.5 {
                        measuredDiffHeight = height
                    }
                }
            )
            .frame(height: measuredDiffHeight ?? highlights.unified.estimatedCardHeight(typography: typography))
        }
        .background(Color(nsColor: .textBackgroundColor))
        .overlay(
            RoundedRectangle(cornerRadius: 7)
                .stroke(isSelected ? Color.accentColor : Color.primary.opacity(0.12), lineWidth: 1)
        )
        .clipShape(RoundedRectangle(cornerRadius: 7))
        .contentShape(Rectangle())
        .onTapGesture(perform: onSelect)
        .accessibilityElement(children: .contain)
    }

    private var statusTitle: String {
        if isUnresolved {
            return Localized.Merge.unresolved
        }
        return pick.map { Localized.Merge.usingSource(source: choiceName($0)) } ?? Localized.Repo.resolved
    }

    private func choiceName(_ choice: MergeHunkChoice) -> String {
        switch choice {
            case .left: sideName(.left)
            case .base: sideName(.base)
            case .right: sideName(.right)
            case .leftThenRight: Localized.Merge.sideOrder(first: sideName(.left), second: sideName(.right))
            case .reset: Localized.Merge.unresolved
            case .rightThenLeft: Localized.Merge.sideOrder(first: sideName(.right), second: sideName(.left))
        }
    }

    private func canPick(_ choice: MergeHunkChoice) -> Bool {
        isUnresolved || (canRevisePick && pick != nil && pick != choice)
    }

    private func orderedChoice(_ choice: MergeHunkChoice) -> some View {
        Button(choiceName(choice)) { onUseSource(choice) }
            .disabled(!canPick(choice))
    }

    private func actionButton(
        _ title: String,
        shortcut: AppShortcut? = nil,
        source: MergeHunkChoice
    ) -> some View {
        Button { onUseSource(source) } label: {
            HStack(spacing: 4) {
                Text(title)
                if let shortcut {
                    Text(shortcut.symbol)
                        .foregroundStyle(.tertiary)
                }
            }
            .jayjayFont(10)
            .foregroundStyle(.secondary)
        }
        .buttonStyle(.plain)
        .lineLimit(1)
        .accessibilityLabel(title)
        .disabled(!canPick(source))
        .help(title)
    }
}
