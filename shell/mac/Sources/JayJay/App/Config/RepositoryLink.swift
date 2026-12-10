import Foundation
import JayJayCore

struct RepositoryLink: Equatable {
    let path: String
    let revset: String?
    let change: String?
    let file: String?

    init?(url: URL) {
        guard url.scheme == URLScheme.scheme, url.host == URLScheme.hostOpen,
              let items = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems
        else { return nil }
        let value = { (name: String) in
            items.first { $0.name == name }?.value.flatMap { $0.isEmpty ? nil : $0 }
        }
        guard let path = value("path") else { return nil }
        self.path = path
        revset = value("revset")
        change = value("change")
        file = value("file")
    }

    var navigates: Bool {
        revset != nil || change != nil || file != nil
    }

    /// Applies the revset, change and file in order; returns the message for the first step that fails.
    @MainActor
    func failure(following repository: ScriptRepository) async -> String? {
        if let revset, (try? await repository.applyRevset(revset)) == nil {
            return Localized.Repo.linkRevsetFailed(revset: revset)
        }
        if let change, (try? await repository.selectChange(change)) == nil {
            return Localized.Repo.linkChangeFailed(change: change)
        }
        if let file, (try? await repository.showFile(file)) == nil {
            return Localized.Repo.linkFileFailed(file: file)
        }
        return nil
    }
}
