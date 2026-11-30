import JayJayCore

struct MoveFilesPayload: Equatable {
    let sourceCommitId: String
    let sourceRev: String
    let paths: [String]
    let fileCount: Int
    let singleFileName: String?

    static func make(
        source: ChangeInfo,
        isCompareMode: Bool,
        hunks: [DiffHunk]
    ) -> MoveFilesPayload? {
        guard !isCompareMode,
              !source.isImmutable,
              !hunks.isEmpty,
              !hunks.contains(where: \.isSubmodulePlaceholder)
        else {
            return nil
        }
        let paths = hunks.flatMap(\.changedPaths)
        let singleFileName: String? = hunks.count == 1
            ? hunks[0].path.split(separator: "/").last.map(String.init) ?? hunks[0].path
            : nil
        return MoveFilesPayload(
            sourceCommitId: source.commitId.id,
            sourceRev: source.selectionRevision,
            paths: paths,
            fileCount: hunks.count,
            singleFileName: singleFileName
        )
    }
}

struct MoveDiffSelectionPayload: Equatable {
    let sourceCommitId: String
    let sourceRev: String
    let selections: [DiffEditFileSelection]
    let lineCount: Int
    let ignoreWhitespace: Bool
}

struct MoveToChangeGhostContent: Equatable {
    let label: String
    let systemImage: String

    static func forFiles(count: Int, singleFileName: String?) -> Self {
        Self(
            label: singleFileName ?? Localized.Repo.fileCount(count: count),
            systemImage: count == 1 ? "doc" : "doc.on.doc"
        )
    }

    static func forDiffSelection(lineCount: Int) -> Self {
        Self(
            label: Localized.Repo.lineCount(count: lineCount),
            systemImage: "text.line.first.and.arrowtriangle.forward"
        )
    }
}

enum MoveToChangePayload: Equatable {
    case files(MoveFilesPayload)
    case diffSelection(MoveDiffSelectionPayload)

    var sourceCommitId: String {
        switch self {
            case let .files(payload): payload.sourceCommitId
            case let .diffSelection(payload): payload.sourceCommitId
        }
    }

    var ghostContent: MoveToChangeGhostContent {
        switch self {
            case let .files(payload):
                .forFiles(count: payload.fileCount, singleFileName: payload.singleFileName)
            case let .diffSelection(payload):
                .forDiffSelection(lineCount: payload.lineCount)
        }
    }

    func toastMessage(destinationLabel: String) -> String {
        switch self {
            case let .files(payload):
                if let name = payload.singleFileName {
                    return Localized.Repo.movedFileInto(file: name, destination: destinationLabel)
                }
                return Localized.Repo.movedFilesInto(count: payload.fileCount, destination: destinationLabel)
            case let .diffSelection(payload):
                return Localized.Repo.movedLinesInto(count: payload.lineCount, destination: destinationLabel)
        }
    }
}

struct MoveToChangeDragState {
    let payload: MoveToChangePayload
    var hoveredCommitId: String?
    var isRefused = false
}

enum MoveToChangeTargetState: Equatable {
    case ignored
    case refused
    case valid
}

enum MoveToChangeDragPolicy {
    static func targetState(for change: ChangeInfo, sourceCommitId: String) -> MoveToChangeTargetState {
        if change.commitId.id == sourceCommitId {
            return .ignored
        }
        if change.isImmutable {
            return .refused
        }
        return .valid
    }

    static func destinations(in entries: [GraphEntry], sourceCommitId: String) -> [ChangeInfo] {
        entries
            .map(\.change)
            .filter { targetState(for: $0, sourceCommitId: sourceCommitId) == .valid }
    }

    static func searchText(for change: ChangeInfo) -> String {
        var parts = [change.changeId.id]
        let summary = firstDescriptionLine(change.description)
        if !summary.isEmpty {
            parts.append(summary)
        }
        parts.append(contentsOf: change.bookmarks)
        if change.isWorkingCopy {
            parts.append("@")
        }
        return parts.joined(separator: " ")
    }

    static func firstDescriptionLine(_ description: String) -> String {
        let line = description.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false).first ?? ""
        return line.trimmingCharacters(in: .whitespacesAndNewlines)
    }
}
