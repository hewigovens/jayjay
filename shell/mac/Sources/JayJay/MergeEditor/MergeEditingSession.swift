import Foundation
import JayJayCore
import Observation

@MainActor
protocol MergeEditingSession: AnyObject, Observable {
    var path: String { get }
    var left: String { get }
    var base: String { get }
    var right: String { get }
    var result: String { get set }
    var resultMode: MergeResultMode { get set }
    var isText: Bool { get }
    var canSave: Bool { get }
    var canUseSources: Bool { get }
    var showsSources: Bool { get }
    var isLoading: Bool { get }
    var isSaving: Bool { get }
    var selectedSource: MergeHunkSource? { get set }
    var agentPrompt: String? { get }
    var picks: [UInt32: MergeHunkChoice] { get set }
    var editedByHand: Bool { get set }
    var loadError: String? { get }
    var actionError: String? { get set }
    var unresolvedCount: Int { get }
    var highlights: MergeEditorHighlights? { get }

    func useSource(_ source: MergeHunkSource)
    func sideLabel(_ source: MergeHunkSource) -> String?
    func sideDetail(_ source: MergeHunkSource) -> String?
}

struct MergeEditState: Equatable {
    var result: String
    var picks: [UInt32: MergeHunkChoice]
    var selectedSource: MergeHunkSource?
    var editedByHand: Bool
}

extension MergeEditingSession {
    var agentPrompt: String? { nil }

    func sideDetail(_: MergeHunkSource) -> String? { nil }

    var hasEdits: Bool {
        selectedSource != nil || highlights.map { result != $0.resultText } ?? false
    }

    var editState: MergeEditState {
        get { MergeEditState(result: result, picks: picks, selectedSource: selectedSource, editedByHand: editedByHand) }
        set {
            result = newValue.result
            picks = newValue.picks
            selectedSource = newValue.selectedSource
            editedByHand = newValue.editedByHand
        }
    }

    func resultChanged() {
        selectedSource = nil
        picks = [:]
        editedByHand = result != highlights?.resultText
    }

    func recordingUndo(_ undoManager: UndoManager?, _ change: () -> Void) {
        let before = editState
        change()
        if editState != before {
            registerUndo(restoring: before, undoManager)
        }
    }

    private func registerUndo(restoring state: MergeEditState, _ undoManager: UndoManager?) {
        undoManager?.registerUndo(withTarget: self) { session in
            MainActor.assumeIsolated {
                let current = session.editState
                session.editState = state
                session.registerUndo(restoring: current, undoManager)
            }
        }
    }

    func useWholeSource(_ source: MergeHunkSource, undoManager: UndoManager?) {
        recordingUndo(undoManager) {
            useSource(source)
            picks = [:]
        }
    }

    func useHunkSource(_ hunk: MergeEditorHunk, _ source: MergeHunkChoice, undoManager: UndoManager?) -> Bool {
        guard let highlights, canUseHunkSource(hunk, source) else { return false }
        do {
            let updated = try mergeResultPickHunk(
                original: highlights.resultText,
                hunks: highlights.hunks.map(\.hunk),
                picks: picks.map { MergeHunkPick(index: $0.key, source: $0.value) },
                result: result,
                pick: MergeHunkPick(index: hunk.index, source: source)
            )
            recordingUndo(undoManager) {
                result = updated
                picks[hunk.index] = source == .reset ? nil : source
                selectedSource = nil
            }
            actionError = nil
            return true
        } catch {
            actionError = error.friendlyDescription
            return false
        }
    }

    /// A resolved hunk can only switch sides while its pick is still what produced the result.
    func canUseHunkSource(_ hunk: MergeEditorHunk, _ source: MergeHunkChoice) -> Bool {
        if let pick = picks[hunk.index] {
            return !editedByHand && pick != source
        }
        return source != .reset && mergeHunkIsUnresolved(result: result, hunk: hunk)
    }

    func sideName(_ source: MergeHunkSource) -> String {
        sideLabel(source) ?? source.label
    }
}
