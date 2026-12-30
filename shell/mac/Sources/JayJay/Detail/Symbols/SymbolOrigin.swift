import JayJayDiffUI

/// Where a jump to a definition started, and the files it left on show.
struct SymbolOrigin {
    let commitId: String
    let path: String
    let line: DiffSourceLine
    let name: String
    let selection: FileSelection
    var destination: FileSelection

    var place: String {
        let name = path.split(separator: "/").last.map(String.init) ?? path
        return line.newLine.map { "\(name):\($0)" } ?? name
    }
}
