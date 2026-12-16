import JayJayCore
import SwiftUI

struct UndoView: View {
    let operations: RecentOperations?
    let undoing: String?
    @Binding var selectedId: String?
    let isShown: Bool
    let onRestore: (String) -> Void

    @State private var compact = false
    @State private var contextMenuRequest: SelectionContextMenuRequest?
    @FocusState private var isListFocused: Bool
    @Environment(KeyboardFocus.self) private var focus: KeyboardFocus?
    @Environment(\.jayjayTypography) private var typography

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            switch operations {
                case let .entries(entries) where entries.isEmpty:
                    statusMessage(Text(Localized.Repo.noOperationsFound))
                case let .entries(entries):
                    operationList(entries)
                case let .failed(message):
                    statusMessage(Text(message).textSelection(.enabled))
                case nil:
                    LoadingStatus(label: Localized.Oplog.loadingOperationsEllipsis)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AID.Panel.operationLog)
        .onChange(of: operations?.entries.map(\.id.id), initial: true) { previous, _ in
            if let undoing, previous == nil {
                selectedId = operations?.entries.restoreTarget(undoing: undoing)
            } else {
                selectedId = operations?.entries.retainedRestoreTarget(selectedId)
            }
        }
        .onChange(of: isShown) { _, shown in
            isListFocused = shown
        }
    }

    private func statusMessage(_ text: some View) -> some View {
        text
            .jayjayFont(13)
            .foregroundStyle(.secondary)
            .multilineTextAlignment(.center)
            .padding(.horizontal, 16)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func operationList(_ entries: [OpLogEntry]) -> some View {
        List(entries, id: \.id.id, selection: $selectedId) { entry in
            InspectorHistoryRow(
                symbol: OperationIcon.symbol(for: entry.description),
                title: descriptionLabel(entry.description),
                timestampMillis: entry.timestampMillis,
                identifier: entry.id,
                isCurrent: entry.isCurrent,
                compact: compact
            )
            .accessibilityValue(entry.isCurrent ? Localized.Repo.currentBadge : "")
            .selectionContextMenu(for: entry.id.id, request: $contextMenuRequest) {
                Button(Localized.Repo.restore) { onRestore(entry.id.id) }
                    .disabled(entry.isCurrent)
            }
        }
        .listStyle(.plain)
        .onGeometryChange(for: Bool.self) { $0.size.width < 280 * typography.interfaceScale } action: { compact = $0 }
        .scrollContentBackground(.hidden)
        .background(KeyboardOwner())
        .focused($isListFocused)
        .keyboardFocusStop(.operationLogList, isAvailable: isShown) { isListFocused = true }
        .onChange(of: isListFocused) { _, focused in
            focus?.updateInputFocus(.operationLogList, isFocused: focused)
        }
        .onKeyPress(.return, phases: .down) { press in
            guard press.modifiers == .control, let selectedId else { return .ignored }
            contextMenuRequest = SelectionContextMenuRequest(target: selectedId)
            return .handled
        }
    }

    private func descriptionLabel(_ description: String) -> String {
        let trimmed = description.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? Localized.Repo.noDescriptionPlaceholder : trimmed
    }
}

extension RecentOperations {
    var entries: [OpLogEntry] {
        switch self {
            case let .entries(entries): entries
            case .failed: []
        }
    }
}

extension [OpLogEntry] {
    /// Refreshing an open pane can only keep or clear the selected target.
    func retainedRestoreTarget(_ selectedId: String?) -> String? {
        selectedId.flatMap { id in contains(where: { $0.id.id == id }) ? id : nil }
    }

    func restoreTarget(undoing operationId: String) -> String? {
        guard let entry = first(where: { $0.id.id == operationId }),
              entry.parentIds.count == 1,
              let parent = entry.parentIds.first,
              contains(where: { $0.id.id == parent })
        else { return nil }
        return parent
    }
}
