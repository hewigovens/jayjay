import SwiftUI

/// The icon and title of a header action, which keeps its accessible name when only the icon fits.
struct HeaderActionLabel: View {
    let title: String
    let systemImage: String
    var showsTitle = true

    var body: some View {
        HStack(spacing: 4) {
            Image(systemName: systemImage)
            if showsTitle {
                Text(title)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(title)
    }
}
