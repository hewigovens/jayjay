import JayJayCore
import SwiftUI

struct CommitMessageEditor: View {
    @Binding var summary: String
    @Binding var details: String
    var bodyHeight: ClosedRange<CGFloat> = 50 ... 100
    var focusSummaryAtEnd = false
    var participatesInPaneNavigation = false
    @Environment(\.jayjayTypography) private var typography

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            CommitSummaryField(text: $summary, font: typography.nsFont(13, monospaced: true), focusesAtEnd: focusSummaryAtEnd)
                .padding(.horizontal, 11)
                .padding(.vertical, 6)
                .background(Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .stroke(Color.primary.opacity(0.1), lineWidth: 1)
                )
                .keyboardFocusInput(.commitSummary, isAvailable: participatesInPaneNavigation)

            // TextEditor has no native placeholder; overlay one while empty.
            TextEditor(text: $details)
                .jayjayFont(13, design: .monospaced)
                .scrollContentBackground(.hidden)
                .accessibilityIdentifier(AID.CommitBox.draft)
                .keyboardFocusInput(.commitDescription, isAvailable: participatesInPaneNavigation)
                .overlay(alignment: .topLeading) {
                    if details.isEmpty {
                        Text(Localized.Repo.descriptionOptional)
                            .jayjayFont(13, design: .monospaced)
                            .foregroundStyle(.tertiary)
                            // Match the TextEditor's text origin so the placeholder aligns with the cursor.
                            .padding(.leading, 5)
                            .padding(.top, 0)
                            .allowsHitTesting(false)
                            .accessibilityHidden(true)
                    }
                }
                .padding(6)
                .background(Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .stroke(Color.primary.opacity(0.1), lineWidth: 1)
                )
                .frame(minHeight: bodyHeight.lowerBound, maxHeight: bodyHeight.upperBound)
        }
    }
}
