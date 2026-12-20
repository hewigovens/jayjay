import AppKit
import JayJayCore
import SwiftUI

extension BisectVerdict {
    var label: String {
        switch self {
            case .good: Localized.Repo.good
            case .bad: Localized.Repo.bad
            case .skip: Localized.Repo.skip
        }
    }

    var tint: Color {
        switch self {
            case .good: Color.green.opacity(0.2)
            case .bad: Color.red.opacity(0.2)
            case .skip: Color.orange.opacity(0.2)
        }
    }
}

private struct DAGRefsRowBoundsPreferenceKey: PreferenceKey {
    static let defaultValue: Anchor<CGRect>? = nil

    static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
        value = value ?? nextValue()
    }
}

struct DAGRow: View {
    @Environment(\.colorScheme) var colorScheme
    @Environment(\.jayjayTypography) var typography
    @Environment(\.appThemes) var appThemes
    var repo: JayJayRepo?
    let viewModel: DAGRowViewModel
    var actions: (any DAGActions & BookmarkActions & TagActions)?
    var onRequest: ((DAGRequest) -> Void)?
    var trunkName = "trunk"
    var prHostName: String?
    var conflictedBookmarkNames: Set<String> = []
    var remoteTagNames: Set<String> = []
    var workspacesByName: [String: WorkspaceInfo] = [:]
    var refreshMode: RefreshMode = .refresh
    var onBookmarkDragChanged: ((String, String, DragGesture.Value) -> Void)?
    var onBookmarkDragEnded: ((String, DragGesture.Value) -> Void)?
    @State private var isContextTarget = false

    /// Non-private: read by the DAGRow+Refs extension.
    var change: ChangeInfo {
        viewModel.change
    }

    var body: some View {
        let viewModel = viewModel.contextTargeted(isContextTarget)
        rowBody(viewModel)
            .modifier(DAGRowWiggle(isArmed: viewModel.isRebaseArmed))
            .contentShape(Rectangle())
            .onHover { isContextTarget = $0 }
    }

    private func summaryColumn(_ viewModel: DAGRowViewModel) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            refsRow
                .lineLimit(1)
                .anchorPreference(key: DAGRefsRowBoundsPreferenceKey.self, value: .bounds) { $0 }

            HStack(spacing: 6) {
                if let badge = viewModel.bisectBadge {
                    Text(badge.label)
                        .jayjayFont(10, weight: .semibold)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(badge.tint, in: Capsule())
                }
                if let descriptionLine = viewModel.descriptionLine {
                    Text(descriptionLine)
                        .jayjayFont(13, weight: .medium).lineLimit(2)
                        .help(change.description)
                } else {
                    Text(Localized.Repo.noDescriptionPlaceholder).jayjayFont(13).foregroundStyle(.tertiary)
                }
            }

            HStack(spacing: 6) {
                Text(change.commitId.highlighted(
                    font: typography.identifierFont,
                    prefixColor: appThemes.colors(for: colorScheme).commitIdPrefix
                ))
                .fixedSize(horizontal: true, vertical: false)
                .help(Localized.Repo.commitNamed(id: change.commitId.id))
                .accessibilityLabel(Localized.Repo.commitLabel(id: change.commitId.compact))
                CommitAvatar(author: change.author, repo: repo, commit: change.commitId.id, size: 14)
                Text(change.author.name)
                Text(change.isRoot ? Localized.Repo.rootChange : Date.relativeLabel(millis: change.committedAtMillis)).foregroundStyle(.secondary)
            }
            .jayjayFont(11).lineLimit(1).truncationMode(.tail).foregroundStyle(.secondary)
        }
        .padding(.vertical, dagRowVerticalPadding)
        .padding(.trailing, 10)
    }

    private func rowBody(_ viewModel: DAGRowViewModel) -> some View {
        HStack(alignment: .top, spacing: 0) {
            Color.clear.frame(width: viewModel.graphWidth)
            summaryColumn(viewModel)
            Spacer(minLength: 0)
        }
        .overlayPreferenceValue(DAGRefsRowBoundsPreferenceKey.self) { refsRowBounds in
            GeometryReader { geo in
                DAGGraphColumn(
                    viewModel: viewModel,
                    nodeCenterY: refsRowBounds.map { geo[$0].midY } ?? dagFallbackNodeCenterY
                )
                .frame(width: viewModel.graphWidth)
            }
            .allowsHitTesting(false)
        }
        .padding(.leading, dagRowLeadingPadding)
        .background(viewModel.rowBackground)
        .scaleEffect(viewModel.scale)
        .opacity(viewModel.opacity)
        .overlay(alignment: .leading) {
            if let accent = viewModel.leadingAccentColor {
                RoundedRectangle(cornerRadius: 2, style: .continuous)
                    .fill(accent)
                    .frame(width: 3)
            }
        }
        .overlay {
            switch viewModel.outlineState {
                case .hoverTarget?:
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(Color.accentColor, lineWidth: 2)
                        .padding(.vertical, 2)
                case .refusedTarget?:
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(Color.red, lineWidth: 2)
                        .padding(.vertical, 2)
                case .armed?:
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(
                            Color.accentColor.opacity(0.7),
                            style: StrokeStyle(lineWidth: 1.5, dash: [5, 4])
                        )
                        .padding(.vertical, 2)
                case nil:
                    EmptyView()
            }
        }
        .overlay(alignment: .trailing) {
            if let dragTargetText = viewModel.dragTargetText {
                dragTargetBubble(dragTargetText)
                    .padding(.trailing, 10)
            }
        }
    }

    private func dragTargetBubble(_ text: String) -> some View {
        HStack(spacing: 6) {
            Text(text)
                .jayjayFont(10, weight: .medium)
                .lineLimit(1)
            if viewModel.showsReturnHint {
                hintChip("return")
            }
            if viewModel.showsEscapeChip {
                hintChip("esc")
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .background(
            viewModel.isRebaseHoverTarget ? Color.accentColor.opacity(0.14) : Color.clear,
            in: Capsule()
        )
        .glassEffect(in: Capsule())
        .overlay(
            Capsule()
                .stroke(Color.accentColor.opacity(viewModel.isRebaseHoverTarget ? 0.5 : 0.2), lineWidth: 1)
        )
    }

    private func hintChip(_ text: String) -> some View {
        Text(text.uppercased())
            .jayjayFont(8, weight: .semibold, design: .monospaced)
            .foregroundStyle(.secondary)
            .padding(.horizontal, 4)
            .padding(.vertical, 2)
            .background(Color.primary.opacity(0.06), in: Capsule())
    }
}

/// A modifier rather than a TimelineView branch: swapping the row's view when it arms cancels the drag in flight.
private struct DAGRowWiggle: ViewModifier {
    let isArmed: Bool
    @State private var tilted = false

    func body(content: Content) -> some View {
        content
            .rotationEffect(.degrees(isArmed ? (tilted ? 1.1 : -1.1) : 0))
            .animation(isArmed ? .easeInOut(duration: 0.09).repeatForever(autoreverses: true) : .default, value: tilted)
            .onChange(of: isArmed) { _, armed in tilted = armed }
    }
}
