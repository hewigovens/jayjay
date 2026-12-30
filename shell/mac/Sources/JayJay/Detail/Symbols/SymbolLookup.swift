import JayJayCore
import Observation

@MainActor
@Observable
final class SymbolLookup {
    struct Preview {
        let text: String
        let highlightedLines: [[DiffSpan]]
    }

    let symbol: String
    let path: String
    private let commitId: String
    private let repo: JayJayRepo

    private(set) var search: SymbolSearch?
    private(set) var errorMessage: String?
    private(set) var previews: [String: Preview] = [:]
    var selectedIndex = 0

    init(symbol: String, path: String, commitId: String, repo: JayJayRepo) {
        self.symbol = symbol
        self.path = path
        self.commitId = commitId
        self.repo = repo
    }

    var count: Int {
        search.map { $0.definitions.count + $0.references.count } ?? 0
    }

    var selected: SymbolLocation? {
        guard let search, selectedIndex < count else { return nil }
        let definitions = search.definitions
        return selectedIndex < definitions.count ? definitions[selectedIndex] : search.references[selectedIndex - definitions.count]
    }

    func move(_ delta: Int) {
        selectedIndex = max(0, min(count - 1, selectedIndex + delta))
    }

    func load() async {
        let (repo, commitId, symbol, path) = (repo, commitId, symbol, path)
        let result = await Task.detached(priority: .userInitiated) {
            Result { try repo.findSymbol(rev: commitId, symbol: symbol, from: path) }
        }.value
        switch result {
            case let .success(found): search = found
            case let .failure(error): errorMessage = error.friendlyDescription
        }
    }

    func jumpTarget(clickedLine: UInt32?, shownPaths: [String]) -> SymbolLocation? {
        // Only a single definition is jumped to, and more would cost the main thread a copy of each.
        guard let definitions = search?.definitions, definitions.count == 1 else { return nil }
        return symbolJumpTarget(definitions: definitions, path: path, line: clickedLine, shownPaths: shownPaths)
    }

    func loadPreview(of path: String) async {
        guard previews[path] == nil else { return }
        let (repo, commitId) = (repo, commitId)
        let result = await Task.detached(priority: .userInitiated) {
            Result {
                let text = try repo.fileContent(rev: commitId, path: path)
                return Preview(text: text, highlightedLines: highlightFileLines(path: path, content: text))
            }
        }.value
        switch result {
            case let .success(preview): previews[path] = preview
            case let .failure(error): errorMessage = error.friendlyDescription
        }
    }
}
