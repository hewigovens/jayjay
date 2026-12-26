import JayJayCore

extension CommitAuthor {
    static func empty(timestampMillis: Int64 = 0) -> CommitAuthor {
        CommitAuthor(name: "", email: "", timestampMillis: timestampMillis)
    }

    var displayName: String {
        commitAuthorDisplayName(author: self)
    }

    var identity: String {
        commitAuthorIdentity(author: self)
    }

    var tooltip: String {
        commitAuthorTooltip(author: self)
    }
}
