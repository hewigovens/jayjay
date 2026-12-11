import JayJayCore

extension JayJayRepo {
    func scriptedChange(_ expression: String) throws -> ChangeInfo {
        guard let resolved = try? log(revset: "latest(\(expression), 2)"), let match = resolved.first else {
            throw ScriptError(number: -1728, message: "No change matches \(expression).")
        }
        guard resolved.count == 1 else {
            throw ScriptError(number: -1728, message: "\(expression) matches more than one change.")
        }
        return match
    }
}
