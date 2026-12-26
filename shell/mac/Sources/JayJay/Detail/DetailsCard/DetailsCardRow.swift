import SwiftUI

struct DetailsCardRow<Icon: View, Content: View>: View {
    let label: String
    @ViewBuilder let icon: () -> Icon
    @ViewBuilder let content: () -> Content
    @Environment(\.jayjayTypography) private var typography

    var body: some View {
        HStack(spacing: 7) {
            icon()
                .jayjayFont(11)
                .foregroundStyle(.secondary)
                .frame(width: 14 * typography.interfaceScale, height: 14 * typography.interfaceScale)
                .accessibilityElement()
                .accessibilityLabel(label)
            content()
        }
    }
}
