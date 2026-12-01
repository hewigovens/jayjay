import AppKit
import JayJayCore
import Observation
import SwiftUI
import UniformTypeIdentifiers

extension UTType {
    static let jayjayMoveToChange = UTType(exportedAs: "dev.hewig.jayjay.move-to-change", conformingTo: .data)
}

@MainActor
@Observable
final class MoveToChangeCoordinator {
    var dragState: MoveToChangeDragState?

    @ObservationIgnored var entriesProvider: () -> [GraphEntry] = { [] }
    @ObservationIgnored var conflictedBookmarksProvider: () -> Set<String> = { [] }
    @ObservationIgnored var performMove: (MoveToChangePayload, ChangeInfo) -> Void = { _, _ in }

    @ObservationIgnored private var onDragComplete: (() -> Void)?
    @ObservationIgnored private let pickerPanel = PickerPanel()
    @ObservationIgnored private var pickerCommitIds: Set<String> = []
    /// A cancelled drag reports no end, so the next drag in any window clears it.
    private static weak var dragOwner: MoveToChangeCoordinator?

    static func makeItemProvider() -> NSItemProvider {
        NSItemProvider(item: Data() as NSSecureCoding, typeIdentifier: UTType.jayjayMoveToChange.identifier)
    }

    func beginDrag(payload: MoveToChangePayload, onComplete: (() -> Void)? = nil) {
        if Self.dragOwner !== self {
            Self.dragOwner?.cancelDrag()
            Self.dragOwner = self
        }
        dragState = MoveToChangeDragState(payload: payload)
        onDragComplete = onComplete
    }

    func updateDrop(over change: ChangeInfo) -> DropProposal {
        guard let payload = dragState?.payload else {
            return DropProposal(operation: .cancel)
        }
        let targetState = MoveToChangeDragPolicy.targetState(for: change, sourceCommitId: payload.sourceCommitId)
        dragState?.hoveredCommitId = targetState == .ignored ? nil : change.commitId.id
        dragState?.isRefused = targetState == .refused
        switch targetState {
            case .valid:
                return DropProposal(operation: .move)
            case .refused:
                return DropProposal(operation: .forbidden)
            case .ignored:
                return DropProposal(operation: .cancel)
        }
    }

    func clearDropHover(for commitId: String) {
        guard dragState?.hoveredCommitId == commitId else { return }
        dragState?.hoveredCommitId = nil
        dragState?.isRefused = false
    }

    @discardableResult
    func performDrop(on change: ChangeInfo) -> Bool {
        guard let payload = dragState?.payload else { return false }
        let targetState = MoveToChangeDragPolicy.targetState(for: change, sourceCommitId: payload.sourceCommitId)
        let completion = onDragComplete
        cancelDrag()
        guard targetState == .valid, isCurrent(payload, into: change) else { return false }
        performMove(payload, change)
        completion?()
        return true
    }

    func cancelDrag() {
        dragState = nil
        onDragComplete = nil
    }

    func handleGraphChange(entries: [GraphEntry]) {
        guard dragState != nil || !pickerCommitIds.isEmpty else { return }
        let shown = Set(entries.map(\.change.commitId.id))
        if !pickerCommitIds.isSubset(of: shown) {
            dismissPicker()
        }
        guard let state = dragState else { return }
        let hoveredShown = state.hoveredCommitId.map(shown.contains) ?? true
        if !shown.contains(state.payload.sourceCommitId) || !hoveredShown {
            cancelDrag()
        }
    }

    /// A move acts on what was rendered, so a source or destination rewritten since cancels it.
    private func isCurrent(_ payload: MoveToChangePayload, into destination: ChangeInfo) -> Bool {
        let shown = Set(entriesProvider().map(\.change.commitId.id))
        return shown.contains(payload.sourceCommitId) && shown.contains(destination.commitId.id)
    }

    func openPicker(payload: MoveToChangePayload, onComplete: (() -> Void)? = nil) {
        cancelDrag()
        guard let window = NSApp.keyWindow ?? NSApp.mainWindow else { return }
        let destinations = MoveToChangeDragPolicy.destinations(
            in: entriesProvider(),
            sourceCommitId: payload.sourceCommitId
        )
        pickerCommitIds = Set(destinations.map(\.commitId.id)).union([payload.sourceCommitId])
        let conflicted = conflictedBookmarksProvider()
        let rows = destinations.map { change in
            PickerRow(
                id: change.commitId.id,
                searchText: MoveToChangeDragPolicy.searchText(for: change),
                height: 32,
                action: { [weak self] in
                    guard let self, isCurrent(payload, into: change) else { return }
                    performMove(payload, change)
                    onComplete?()
                },
                content: { _ in
                    MoveChangePickerRowView(change: change, conflictedBookmarkNames: conflicted)
                }
            )
        }
        let sections = rows.isEmpty ? [] : [PickerSection(id: "destinations", title: nil, rows: rows)]
        let root = PickerPanelRoot(
            placeholder: Localized.Repo.filter,
            actionLabel: nil,
            onAction: nil,
            sections: sections,
            emptyText: Localized.Repo.noDestinationChanges,
            preselectsFirst: true,
            onDismiss: { [weak pickerPanel] in pickerPanel?.dismiss() }
        )
        pickerPanel.show(
            in: window,
            size: PickerPanelRoot.idealSize(sections: sections, width: 420),
            content: root
        )
    }

    func dismissPicker() {
        pickerCommitIds = []
        pickerPanel.dismiss()
    }
}

struct MoveToChangeDropDelegate: DropDelegate {
    let coordinator: MoveToChangeCoordinator?
    let change: ChangeInfo

    func validateDrop(info: DropInfo) -> Bool {
        guard let coordinator, coordinator.dragState != nil else { return false }
        return info.hasItemsConforming(to: [UTType.jayjayMoveToChange])
    }

    func dropEntered(info _: DropInfo) {
        _ = coordinator?.updateDrop(over: change)
    }

    func dropUpdated(info _: DropInfo) -> DropProposal? {
        coordinator?.updateDrop(over: change) ?? DropProposal(operation: .cancel)
    }

    func dropExited(info _: DropInfo) {
        coordinator?.clearDropHover(for: change.commitId.id)
    }

    func performDrop(info _: DropInfo) -> Bool {
        coordinator?.performDrop(on: change) ?? false
    }
}
