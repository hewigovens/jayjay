import JayJayCore

extension OverviewViewModel {
    var hasLoaded: Bool {
        snapshot != nil || error != nil
    }

    func reload() async {
        load()
        await loadTask?.value
    }

    func select(revision: String) async throws {
        guard let repo else { throw ScriptError.repositoryClosed }
        let match = try await Task.detached { try repo.scriptedChange(revision) }.value
        guard let index = lanes.firstIndex(where: { $0.changes.contains { $0.commitId.id == match.commitId.id } }) else {
            throw ScriptError(number: -1728, message: "\(revision) is not in a lane of the Overview.")
        }
        guard visibleGroups.contains(where: { $0.lanes.contains(UInt32(index)) }) else {
            throw ScriptError(number: -1728, message: "The filter hides the lane of \(revision).")
        }
        selectedLaneId = laneIds[index]
        selectedChangeId = match.commitId.id
    }
}
