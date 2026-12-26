import JayJayDiffUI
import SwiftUI

/// The surface a very long description drops down on, over the files and diff.
struct DescriptionPanelBackground: View {
    @Environment(\.appThemes) private var appThemes
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let shape = UnevenRoundedRectangle(bottomLeadingRadius: 12, bottomTrailingRadius: 12)
        shape
            // Opaque even when the window is tinted, or the diff would show through the text.
            .fill(appThemes.colors(for: colorScheme).readingBackground)
            .stroke(.separator)
            .shadow(color: .black.opacity(colorScheme == .dark ? 0.5 : 0.22), radius: 16, y: 12)
            // The panel hangs from the toolbar: no line above the title and no shadow past the bottom edge.
            .padding(.top, -20)
            .mask(Rectangle().padding(.bottom, -60))
            .contentShape(.rect)
    }
}
