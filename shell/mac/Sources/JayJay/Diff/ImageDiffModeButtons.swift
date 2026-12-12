import JayJayCore
import SwiftUI

struct ImageDiffModeButtons: View {
    @Environment(AppSettings.self) private var settings

    var body: some View {
        HStack(spacing: 2) {
            ForEach(ImageDiffMode.allCases, id: \.self) { mode in
                let selected = settings.imageDiffMode == mode
                Button {
                    settings.imageDiffMode = mode
                } label: {
                    Image(systemName: mode.systemImage)
                }
                .buttonStyle(HeaderActionButtonStyle(isActive: selected))
                .help(mode.label)
                .accessibilityLabel(mode.label)
                .accessibilityAddTraits(selected ? .isSelected : [])
                .accessibilityIdentifier(AID.Diff.imageMode(mode.storedID))
            }
        }
    }
}

private extension ImageDiffMode {
    var systemImage: String {
        switch self {
            case .sideBySide: "rectangle.split.2x1"
            case .swipe: "arrow.left.and.line.vertical.and.arrow.right"
            case .onionSkin: "square.2.layers.3d"
        }
    }
}
