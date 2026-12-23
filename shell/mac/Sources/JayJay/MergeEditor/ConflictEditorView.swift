import JayJayCore
import SwiftUI

struct ConflictEditorView: View {
    typealias Save = (ConflictEditorData, String, @escaping @MainActor (String?) -> Void) -> Void

    @State private var session: ConflictEditorSession
    let onSave: Save
    let onRevealParent: (String) -> Void
    let onDone: () -> Void

    init(session: ConflictEditorSession, onSave: @escaping Save, onRevealParent: @escaping (String) -> Void, onDone: @escaping () -> Void) {
        _session = State(initialValue: session)
        self.onSave = onSave
        self.onRevealParent = onRevealParent
        self.onDone = onDone
    }

    var body: some View {
        MergeEditorView(
            session: session,
            headerAccessibilityIdentifier: AID.Conflict.editorModal,
            onCancel: onDone,
            onSave: save,
            inheritedFrom: session.data?.inheritedFrom,
            revealParent: onRevealParent
        )
    }

    private func save() {
        guard let data = session.data, data.isText, !session.isSaving else { return }
        session.isSaving = true
        onSave(data, session.result) { failure in
            session.isSaving = false
            session.actionError = failure
            if failure == nil {
                onDone()
            }
        }
    }
}
