import JayJayCore
import SwiftUI

struct InspectorHistoryRow: View {
    let symbol: String
    let title: String
    let timestampMillis: Int64
    let identifier: ShortId?
    var detail: String?
    var isCurrent = false
    var compact = false

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.jayjayTypography) private var typography
    @Environment(\.appThemes) private var appThemes

    var body: some View {
        HStack(spacing: 10) {
            operationIcon
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(title)
                        .jayjayFont(13, weight: isCurrent ? .semibold : .regular)
                    if isCurrent, !compact {
                        Text(Localized.Repo.currentBadge)
                            .fixedSize()
                            .jayjayFont(9)
                            .foregroundStyle(Color.blue.mix(with: .primary, by: colorScheme == .dark ? 0.5 : 0.35))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2.5)
                            .background(Color.blue.opacity(colorScheme == .dark ? 0.28 : 0.14), in: Capsule())
                    }
                }
                if let detail {
                    Text(detail)
                        .jayjayFont(11)
                        .foregroundStyle(.secondary)
                } else {
                    timestamp
                }
            }
            Spacer(minLength: 0)
            if let identifier {
                VStack(alignment: .trailing, spacing: 3) {
                    Text(identifier.highlighted(
                        font: typography.identifierFont,
                        prefixColor: appThemes.colors(for: colorScheme).changeIdPrefix
                    ))
                    if detail != nil { timestamp }
                }
            } else {
                Image(systemName: "chevron.right")
                    .jayjayFont(10)
                    .foregroundStyle(.tertiary)
            }
        }
        .lineLimit(1)
        .overlay(alignment: .leading) {
            if isCurrent, compact {
                Capsule().fill(Color.accentColor).frame(width: 3).offset(x: -6)
            }
        }
        .padding(.vertical, 2)
        .contentShape(Rectangle())
    }

    private var timestamp: some View {
        Text(Date.abbreviatedRelativeLabel(millis: timestampMillis))
            .jayjayFont(11)
            .foregroundStyle(.tertiary)
    }

    private var operationIcon: some View {
        let size: CGFloat = switch symbol {
            case "clock.arrow.circlepath": 14
            case "plus.circle", "checkmark.circle", "arrow.down.circle": 15
            case "bookmark": 16
            default: 13
        }
        return Image(systemName: symbol)
            .jayjayFont(size)
            .foregroundStyle(.secondary)
            .frame(width: 18)
    }
}
