import JayJayCore
import SwiftUI

extension MergeEditorView {
    var sourcesPane: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Text(Localized.Repo.sources)
                    .jayjayFont(12, weight: .semibold)
                Text(Localized.Repo.useACompleteSideAsThe)
                    .jayjayFont(11)
                    .foregroundStyle(.secondary)
                Spacer()
                Button {
                    showsBase.toggle()
                } label: {
                    Label(
                        showsBase ? Localized.Merge.showSides : Localized.Merge.showBase,
                        systemImage: showsBase ? "arrow.uturn.backward" : "eye"
                    )
                    .jayjayFont(11)
                    .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier(AID.ExternalTool.baseVisibility)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            Divider()
            sourcePanes
        }
    }

    @ViewBuilder
    private var sourcePanes: some View {
        if showsBase {
            sourcePane(.base, content: session.base)
        } else {
            HSplitView {
                sourcePane(.left, content: session.left)
                sourcePane(.right, content: session.right)
            }
        }
    }

    private func sourcePane(_ source: MergeHunkSource, content: String) -> some View {
        let name = session.sideName(source)
        return VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(name)
                    .jayjayFont(12, weight: .semibold)
                    .lineLimit(1)
                    .layoutPriority(1)
                    .help(name)
                if let detail = session.sideDetail(source) {
                    Text(detail)
                        .jayjayFont(11, design: .monospaced)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .help(detail)
                }
                Spacer()
                Button(Localized.Merge.useSource(source: name)) {
                    session.useWholeSource(source, undoManager: undoManager)
                }
                .buttonStyle(.plain)
                .jayjayFont(11, weight: .medium)
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .layoutPriority(1)
                .help(Localized.Merge.useSource(source: name))
                .disabled(!session.canUseSources)
                .accessibilityIdentifier(AID.ExternalTool.useSource(source.slug))
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 7)
            Divider()
            CodeTextView(
                path: session.path,
                text: .constant(content.isEmpty ? "∅" : content),
                isEditable: false,
                wrapsLines: true,
                accessibilityIdentifier: AID.Conflict.editorSource(source.slug),
                preparedText: content,
                preparedHighlightedLines: sourceHighlights(source)?.spans,
                preparedLineStyles: sourceHighlights(source)?.lineStyles,
                mergeScroll: scroll,
                mergePane: source.pane
            )
            .accessibilityLabel(name)
        }
    }

    private func sourceHighlights(_ source: MergeHunkSource) -> MergeSourceHighlights? {
        switch source {
            case .left: session.highlights?.left
            case .base: session.highlights?.base
            case .right: session.highlights?.right
        }
    }
}
