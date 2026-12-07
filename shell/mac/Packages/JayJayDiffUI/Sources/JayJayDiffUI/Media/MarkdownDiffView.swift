import Foundation
import JayJayCore
import SwiftUI

public struct MarkdownDiffView: View {
    public let oldMarkdown: String?
    public let markdown: String?
    private let location: RepoPreviewLocation?
    private let renderPlan: MarkdownRenderPlan

    /// `location` addresses the Markdown file within its repo root so image references — relative or parent-relative — resolve inside the checkout; nil renders without local assets.
    public init(oldMarkdown: String? = nil, markdown: String?, location: RepoPreviewLocation? = nil) {
        self.oldMarkdown = oldMarkdown
        self.markdown = markdown
        self.location = location
        renderPlan = Self.renderPlan(old: oldMarkdown, new: markdown)
    }

    public var body: some View {
        Group {
            switch renderPlan {
                case .empty:
                    Text(Localized.Diff.noPostChangeMarkdownContent)
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                case let .web(old, new):
                    MarkdownWebPreview(oldMarkdown: old, newMarkdown: new, location: location)
                case let .plainPreview(preview, truncated):
                    ScrollView {
                        VStack(alignment: .leading, spacing: 12) {
                            if truncated {
                                Text(Localized.Diff.largeMarkdownPreviewTruncatedToKeep)
                                    .font(.callout)
                                    .foregroundStyle(.secondary)
                            }
                            Text(preview)
                                .font(.system(.body, design: .monospaced))
                                .textSelection(.enabled)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .padding(18)
                    }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(nsColor: .textBackgroundColor))
    }

    static let richMarkdownByteLimit = 256 * 1024
    static let largePlainPreviewCharacterLimit = 80000

    static func renderPlan(for markdown: String?) -> MarkdownRenderPlan {
        renderPlan(old: nil, new: markdown)
    }

    static func renderPlan(old: String?, new: String?) -> MarkdownRenderPlan {
        let oldText = old ?? ""
        let newText = new ?? ""
        guard !oldText.isEmpty || !newText.isEmpty else { return .empty }
        if max(oldText.utf8.count, newText.utf8.count) > richMarkdownByteLimit {
            let previewSource = newText.isEmpty ? oldText : newText
            let prefix = previewSource.prefix(largePlainPreviewCharacterLimit + 1)
            if prefix.count > largePlainPreviewCharacterLimit {
                return .plainPreview(
                    String(prefix.dropLast()),
                    truncated: true
                )
            }
            return .plainPreview(String(prefix), truncated: false)
        }
        return .web(old: oldText, new: newText)
    }
}

enum MarkdownRenderPlan: Equatable {
    case empty
    case web(old: String, new: String)
    case plainPreview(String, truncated: Bool)
}
