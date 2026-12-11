import AppKit

@objc(ShowOverviewScriptCommand)
final class ShowOverviewScriptCommand: NSScriptCommand {
    override func performDefaultImplementation() -> Any? {
        MainActor.assumeIsolated {
            do {
                let path = try absolutePathParameter()
                let manager = try ScriptingHost.launchedWindowManager()
                let filter = evaluatedArguments?["filter"] as? String
                let revision = evaluatedArguments?["revision"] as? String
                complete {
                    let root = try await ScriptingHost.workspaceRoot(containing: path)
                    let wasOpen = manager.overview(at: root) != nil
                    manager.openOverview(for: root)
                    guard let overview = await manager.loadedOverview(at: root, timeout: .seconds(30)) else {
                        throw ScriptError(number: -1712, message: "The Overview window did not load within 30 seconds.")
                    }
                    if wasOpen {
                        await overview.reload()
                    }
                    if let error = overview.error {
                        throw ScriptError(number: -10000, message: error)
                    }
                    if let filter {
                        overview.filter = filter
                    }
                    if let revision {
                        try await overview.select(revision: revision)
                    }
                    return overview.selectedLaneId
                }
            } catch {
                (error as? ScriptError)?.report(to: self)
            }
            return nil
        }
    }
}
