import Foundation
import JayJayDiffUI

struct FileLineReveal: Equatable {
    let id = UUID()
    let path: String
    let line: DiffSourceLine
    let name: String
    /// Set until the stack of diffs has scrolled to the file, which a lazy stack has not built before.
    var waitsForStack = false
}
