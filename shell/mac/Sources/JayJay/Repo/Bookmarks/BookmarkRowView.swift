import JayJayCore
import SwiftUI

struct BookmarkRowView: View {
    let bookmark: BookmarkInfo
    let caption: String?
    var remote: String?

    private static let nameFontSize: CGFloat = 13

    static func name(_ bookmark: BookmarkInfo, remote: String?) -> String {
        remote.map { "\(bookmark.name)@\($0)" } ?? bookmark.name
    }

    /// Row width that shows `name` untruncated: the text plus the cloud icon, spacing and row insets.
    static func width(forName name: String) -> CGFloat {
        ceil((name as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: nameFontSize)]).width) + 64
    }

    static func caption(for bookmark: BookmarkInfo) -> String? {
        if !bookmark.trackedRemotes.isEmpty {
            return bookmark.trackedRemotes.map { "@\($0)" }.joined(separator: ", ")
        }
        if !bookmark.availableRemotes.isEmpty {
            return Localized.Repo.remoteAvailable(remotes: bookmark.availableRemotes.map { "@\($0)" }.joined(separator: ", "))
        }
        return nil
    }

    private var name: String {
        Self.name(bookmark, remote: remote)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 1) {
            HStack(spacing: 6) {
                Text(name)
                    .font(.system(size: Self.nameFontSize))
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .help(name)
                Image(systemName: remote != nil ? "cloud" : bookmark.isTrackingRemote ? "cloud.fill" : "cloud.slash")
                    .imageScale(.small)
                    .foregroundStyle(bookmark.isTrackingRemote ? .secondary : .tertiary)
                Spacer(minLength: 8)
            }
            if let caption {
                Text(caption)
                    .font(.system(size: 10))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
        }
        .padding(.horizontal, 14)
    }
}
