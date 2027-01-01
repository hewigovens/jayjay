import JayJayCore
import SwiftUI

/// Places the details beside a description as a card, or under it as plain rows.
struct DescriptionDetailsLayout: Layout {
    static let rowGap: CGFloat = 12

    let layout: DescriptionLayout?
    /// The most the text and details may take together; the text gives way first.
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

    private func plan(width: CGFloat, subviews: Subviews) -> Plan {
        guard let text = subviews.first else { return Plan(text: .zero, card: .zero) }
        func height(_ subview: LayoutSubview, width: CGFloat, limit: CGFloat? = nil) -> CGFloat {
            subview.sizeThatFits(ProposedViewSize(width: width, height: limit.map { max(0, $0) })).height
        }
        guard let layout, subviews.count > 1 else {
            return Plan(text: CGRect(x: 0, y: 0, width: width, height: height(text, width: width)), card: .zero)
        }
        if layout.cardBesideText {
            let cardWidth = CGFloat(layout.cardWidth)
            let textWidth = max(0, width - cardWidth - CGFloat(layout.columnGap))
            let textHeight = height(text, width: textWidth, limit: maximumHeight)
            // As tall as the text, so the actions under the card end the header.
            let cardHeight = max(textHeight, height(subviews[1], width: cardWidth))
            return Plan(
                text: CGRect(x: 0, y: 0, width: textWidth, height: textHeight),
                card: CGRect(x: width - cardWidth, y: 0, width: cardWidth, height: cardHeight)
            )
        }
        let cardHeight = height(subviews[1], width: width)
        let textHeight = height(text, width: width, limit: maximumHeight.map { $0 - Self.rowGap - cardHeight })
        return Plan(
            text: CGRect(x: 0, y: 0, width: width, height: textHeight),
            card: CGRect(x: 0, y: textHeight + Self.rowGap, width: width, height: cardHeight)
        )
    }
}
