import AppKit
import SwiftUI

/// Places the details card beside a description at least as tall as the card, and as plain rows under a shorter one or in a narrow pane.
struct DescriptionDetailsLayout: Layout {
    static let columnGap: CGFloat = 24
    static let rowGap: CGFloat = 12

    let scale: CGFloat
    let minimumTextWidth: CGFloat
    var maximumHeight: CGFloat?

    private struct Plan {
        let text: CGRect
        let card: CGRect
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache _: inout ()) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        let plan = plan(width: width, subviews: subviews)
        return CGSize(width: width, height: max(plan.text.maxY, plan.card.maxY))
    }

    func placeSubviews(in bounds: CGRect, proposal _: ProposedViewSize, subviews: Subviews, cache _: inout ()) {
        let plan = plan(width: bounds.width, subviews: subviews)
        for (subview, frame) in zip(subviews, [plan.text, plan.card]) {
            subview.place(at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY), proposal: ProposedViewSize(frame.size))
        }
    }

    /// Nil when the pane is too narrow for the card to stand beside the text.
    func textWidthBesideCard(in width: CGFloat) -> CGFloat? {
        let textWidth = width - cardWidth - Self.columnGap
        return textWidth >= minimumTextWidth ? textWidth : nil
    }

    private var cardWidth: CGFloat {
        DetailsCardLayout.columnWidth * scale
    }

    private func plan(width: CGFloat, subviews: Subviews) -> Plan {
        guard let text = subviews.first else { return Plan(text: .zero, card: .zero) }
        func height(_ subview: LayoutSubview, width: CGFloat) -> CGFloat {
            subview.sizeThatFits(ProposedViewSize(width: width, height: nil)).height
        }
        guard subviews.count > 1 else {
            return Plan(text: CGRect(x: 0, y: 0, width: width, height: height(text, width: width)), card: .zero)
        }
        if let textWidth = textWidthBesideCard(in: width) {
            let textHeight = height(text, width: textWidth)
            let cardHeight = height(subviews[1], width: cardWidth)
            if textHeight >= cardHeight {
                return Plan(
                    text: CGRect(x: 0, y: 0, width: textWidth, height: textHeight),
                    card: CGRect(x: width - cardWidth, y: 0, width: cardWidth, height: cardHeight)
                )
            }
        }
        let cardHeight = height(subviews[1], width: width)
        let room = maximumHeight.map { max(0, $0 - Self.rowGap - cardHeight) }
        let textHeight = text.sizeThatFits(ProposedViewSize(width: width, height: room)).height
        return Plan(
            text: CGRect(x: 0, y: 0, width: width, height: textHeight),
            card: CGRect(x: 0, y: textHeight + Self.rowGap, width: width, height: cardHeight)
        )
    }
}

extension DescriptionDetailsLayout {
    init(typography: Typography, maximumHeight: CGFloat? = nil) {
        self.init(
            scale: typography.detailsScale, minimumTextWidth: typography.nsFont(12).wrappedLineWidth, maximumHeight: maximumHeight
        )
    }
}

private extension NSFont {
    /// Room for a line hard-wrapped at 72 columns.
    var wrappedLineWidth: CGFloat {
        let sample = "the quick brown fox jumps over the lazy dog"
        return ceil((sample as NSString).size(withAttributes: [.font: self]).width / CGFloat(sample.count) * 72)
    }
}
