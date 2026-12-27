import Foundation
import JayJayCore

protocol ChangeActions: AnyObject {
    func select(changeId: String?)
    func restoreFiles(rev: String, from: String?, paths: [String])
    func deleteFiles(paths: [String])
    func ignoreAndUntrack(paths: [String])
    func split(rev: String, paths: [String], message: String, parallel: Bool)
    func moveToWorkingCopy(rev: String, paths: [String])
    func applyDiffSelection(
        rev: String,
        destination: DiffEditDestination,
        selections: [DiffEditFileSelection],
        message: String,
        ignoreWhitespace: Bool
    )
    func resolveUseOurs(rev: String, path: String)
    func resolveUseTheirs(rev: String, path: String)
    func applyConflictEditor(
        rev: String,
        data: ConflictEditorData,
        content: String,
        completion: @escaping @MainActor (String?) -> Void
    )
    func applyWorkingCopyFileEditor(
        data: FileEditorData,
        content: String,
        completion: @escaping @MainActor (Bool) -> Void
    )
    func resolveInEditor(rev: String, path: String, tool: String)
    func resolveWithMergeEditor(rev: String, path: String)
    func takePendingConflictEditor(commitId: String) -> String?
    var fileRevealRequest: FileRevealRequest? { get }
    func finishFileReveal(shown: Bool)
}
