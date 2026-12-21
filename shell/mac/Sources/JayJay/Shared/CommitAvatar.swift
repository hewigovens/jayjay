import AppKit
import JayJayCore
import SwiftUI

extension EnvironmentValues {
    @Entry var avatarRemote: String?
}

/// A circular author avatar: the cached image when available, else a stable
/// colored monogram. Reads the in-memory cache synchronously so a known avatar
/// never flashes a placeholder while scrolling.
struct CommitAvatar: View {
    @Environment(\.avatarRemote) private var avatarRemote
    let email: String
    let repo: JayJayRepo?
    let commit: String?
    var size: CGFloat = 20
    private let cacheKey: String
    private let monogramColor: Color
    private let monogramInitial: String
    private let store: AvatarStore

    init(author: CommitAuthor, repo: JayJayRepo?, commit: String?, size: CGFloat = 20) {
        self.repo = repo
        self.commit = commit
        email = author.email
        self.size = size
        cacheKey = avatarCacheKey(email: email)
        monogramColor = Color(rgb: avatarMonogramColor(email: email))
        monogramInitial = avatarMonogramInitial(author: author)
        store = AvatarStore.shared(key: cacheKey)
    }

    var body: some View {
        content
            .frame(width: size, height: size)
            .task(id: [cacheKey, commit, avatarRemote]) {
                guard !email.isEmpty else { return }
                await store.load { [repo, commit, email] in
                    loadAvatar(repo: repo, commit: commit, email: email)
                }
            }
    }

    @ViewBuilder private var content: some View {
        if let image = store.image {
            Image(nsImage: image)
                .resizable()
                .scaledToFill()
                .frame(width: size, height: size)
                .clipShape(Circle())
        } else {
            monogram
        }
    }

    private var monogram: some View {
        Circle()
            .fill(monogramColor)
            .overlay(
                Text(monogramInitial)
                    .font(.system(size: size * 0.5, weight: .semibold))
                    .foregroundStyle(.white)
            )
            .frame(width: size, height: size)
    }
}
