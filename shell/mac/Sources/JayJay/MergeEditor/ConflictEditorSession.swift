import Foundation
import JayJayCore
import Observation

@MainActor
@Observable
final class ConflictEditorSession: Identifiable, MergeEditingSession {
    let id = UUID()
    let target: ConflictEditorTarget

    var data: ConflictEditorData? {
        didSet { updateUnresolvedCount() }
    }

    var result = "" {
        didSet { updateUnresolvedCount() }
    }

    var resultMode = MergeResultMode.hunks
    var selectedSource: MergeHunkSource? {
        didSet { updateUnresolvedCount() }
    }

    /// Stored because the editor reads it several times per render and a marker scan walks the whole result.
    private(set) var unresolvedCount = 0
    var picks: [UInt32: MergeHunkChoice] = [:]
    var editedByHand = false
    var highlights: MergeEditorHighlights?
    var isLoading = true
    var isSaving = false
    private(set) var loadError: String?
    var actionError: String?

    init(target: ConflictEditorTarget) {
        self.target = target
    }

    var path: String {
        target.path
    }

    private func updateUnresolvedCount() {
        guard let data, selectedSource == nil else {
            unresolvedCount = 0
            return
        }
        unresolvedCount = Int(externalConflictMarkerCount(content: result, markerLength: data.markerLength))
    }

    var left: String {
        data?.left.content ?? ""
    }

    var base: String {
        data?.base.content ?? ""
    }

    var right: String {
        data?.right.content ?? ""
    }

    var isText: Bool {
        data?.isText == true
    }

    var canSave: Bool {
        isText
    }

    var canUseSources: Bool {
        isText
    }

    var showsSources: Bool {
        data?.sideCount == 2
    }

    func load() async {
        guard isLoading else { return }
        do {
            let target = target
            let prepared = try await Task.detached {
                let data = try target.load()
                let highlights = MergeEditorHighlights(
                    path: data.path,
                    left: data.left.content,
                    base: data.base.content,
                    right: data.right.content,
                    result: data.result,
                    hunks: data.hunks
                )
                return (data, highlights)
            }.value
            data = prepared.0
            result = prepared.0.result
            highlights = prepared.1
        } catch {
            loadError = error.friendlyDescription
        }
        isLoading = false
    }

    func sideLabel(_ source: MergeHunkSource) -> String? {
        data?.side(source).label
    }

    func sideDetail(_ source: MergeHunkSource) -> String? {
        data?.side(source).detail
    }

    var agentPrompt: String? {
        guard let data, data.isText else { return nil }
        return conflictAgentPrompt(data: data, workspace: target.repo.path())
    }

    func useSource(_ source: MergeHunkSource) {
        guard let data, data.isText else { return }
        result = data.side(source).content
        selectedSource = source
    }
}

private extension ConflictEditorData {
    func side(_ source: MergeHunkSource) -> ConflictSide {
        switch source {
            case .left: left
            case .base: base
            case .right: right
        }
    }
}
