import AppKit
import SwiftUI

/// A vertical scroll view whose content keeps one width while a legacy scroller shows and hides, so content that wraps to its width cannot resize itself into toggling the scroller every pass.
struct StableWidthScrollView<Content: View>: View {
    @State var scrollerStyle = NSScroller.preferredScrollerStyle
    @ViewBuilder let content: Content

    var body: some View {
        GeometryReader { pane in
            ScrollView {
                content
                    .frame(width: max(0, pane.size.width - reservedWidth))
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSScroller.preferredScrollerStyleDidChangeNotification)) { _ in
            scrollerStyle = NSScroller.preferredScrollerStyle
        }
    }

    private var reservedWidth: CGFloat {
        scrollerStyle == .legacy ? NSScroller.scrollerWidth(for: .regular, scrollerStyle: .legacy) : 0
    }
}
