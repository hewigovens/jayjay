import AppKit
import JayJayCore

@objc(OpenRepositoryScriptCommand)
final class OpenRepositoryScriptCommand: NSScriptCommand {
    override func performDefaultImplementation() -> Any? {
        MainActor.assumeIsolated {
            do {
                let path = try absolutePathParameter()
                let manager = try ScriptingHost.launchedWindowManager()
                complete {
                    let root = try await ScriptingHost.workspaceRoot(containing: path)
                    guard !manager.isRemovingRepo(at: root) else {
                        throw ScriptError(number: -1728, message: "The repository is being removed: \(path)")
                    }
                    let wasLoaded = manager.registeredViewModel(at: root)?.hasFinishedFirstLoad == true
                    manager.openRepo(root)
                    guard let model = await manager.waitForRegistration(at: root, timeout: .seconds(30)) else {
                        guard !manager.isRemovingRepo(at: root) else {
                            throw ScriptError(number: -1728, message: "The repository is being removed: \(path)")
                        }
                        throw ScriptError(number: -1712, message: "The repository window did not appear within 30 seconds.")
                    }
                    await model.waitForFirstLoad()
                    try ScriptRepository.requireLoaded(model, reportingError: !wasLoaded || model.graphEntries.isEmpty)
                    return ScriptRepository(viewModel: model)
                }
            } catch {
                (error as? ScriptError)?.report(to: self)
            }
            return nil
        }
    }
}
