import JayJayCore
import SwiftUI

struct MarkdownWebPreview: View {
    let oldMarkdown: String
    let newMarkdown: String
    let location: RepoPreviewLocation?
    @State private var source: PreviewWebView.ContentSource?

    var body: some View {
        Group {
            if let source {
                PreviewWebView(source: source)
            } else {
                Color.clear
            }
        }
        .task(id: Request(oldMarkdown: oldMarkdown, newMarkdown: newMarkdown, location: location)) {
            let oldMarkdown = oldMarkdown
            let newMarkdown = newMarkdown
            let html = await Task.detached(priority: .userInitiated) {
                renderMarkdownDiffHtml(oldMarkdown: oldMarkdown, newMarkdown: newMarkdown)
            }.value
            guard !Task.isCancelled else { return }
            source = .renderedHTML(html, location: location)
        }
    }

    private struct Request: Equatable {
        let oldMarkdown: String
        let newMarkdown: String
        let location: RepoPreviewLocation?
    }
}
