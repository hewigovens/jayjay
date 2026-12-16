import JayJayCore

/// The loaded diff keeps its own endpoints: the selection can already point at a newer version while its diff still loads, and the diff cache is keyed by commit.
struct EvologFileDiff {
    let from: String
    let to: String
    let hunk: DiffHunk
}
