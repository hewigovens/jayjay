import SwiftUI

/// One set of details in two shapes: a card with a line each at `columnWidth`, plain wrapping rows when wider.
struct DetailsCardLayout: Layout {
    enum Role: LayoutValueKey {
        case item
        /// Starts a new line of rows.
        case leading
        /// Ends the line of the item before it in a column.
        case summary

        static let defaultValue = Role.item
    }

    struct Item {
        let role: Role
        let width: CGFloat
    }

    static let columnWidth: CGFloat = 340
    static let padding = CGSize(width: 14, height: 8)
    private static let lineHeight: CGFloat = 20
    private static let lineSpacing: CGFloat = 2
    private static let itemSpacing: CGFloat = 18
    private static let summarySpacing: CGFloat = 8

    let scale: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache _: inout ()) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        let height = frames(items: items(subviews), width: width).map(\.maxY).max() ?? 0
        return CGSize(width: width, height: height + (isColumn(width: width) ? Self.padding.height : 0))
    }

    func placeSubviews(in bounds: CGRect, proposal _: ProposedViewSize, subviews: Subviews, cache _: inout ()) {
        for (subview, frame) in zip(subviews, frames(items: items(subviews), width: bounds.width)) {
            subview.place(
                at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.midY),
                anchor: .leading,
                proposal: ProposedViewSize(frame.size)
            )
        }
    }

    private func items(_ subviews: Subviews) -> [Item] {
        subviews.map { Item(role: $0[Role.self], width: $0.sizeThatFits(.unspecified).width) }
    }

    /// One frame per item in the card's coordinates, each as tall as its line.
    func frames(items: [Item], width: CGFloat) -> [CGRect] {
        guard isColumn(width: width) else { return rowFrames(items, width: width) }
        return columnFrames(items, width: width - 2 * Self.padding.width)
            .map { $0.offsetBy(dx: Self.padding.width, dy: Self.padding.height) }
    }

    func isColumn(width: CGFloat) -> Bool {
        width <= Self.columnWidth * scale + 0.5
    }

    private func columnFrames(_ items: [Item], width: CGFloat) -> [CGRect] {
        var frames: [CGRect] = []
        var line = -1
        for (index, item) in items.enumerated() {
            switch item.role {
                case .item, .leading:
                    line += 1
                    let summary = items.dropFirst(index + 1).first.flatMap { $0.role == .summary ? $0 : nil }
                    let room = summary.map { width - $0.width - Self.summarySpacing } ?? width
                    frames.append(frame(x: 0, line: line, width: min(item.width, room)))
                case .summary:
                    frames.append(frame(x: width - item.width, line: max(line, 0), width: item.width))
            }
        }
        return frames
    }

    private func rowFrames(_ items: [Item], width: CGFloat) -> [CGRect] {
        var frames: [CGRect] = []
        var line = 0
        var x: CGFloat = 0
        for item in items {
            let itemWidth = min(item.width, width)
            if x > 0, item.role == .leading || x + itemWidth > width {
                line += 1
                x = 0
            }
            frames.append(frame(x: x, line: line, width: itemWidth))
            x += itemWidth + Self.itemSpacing
        }
        return frames
    }

    private func frame(x: CGFloat, line: Int, width: CGFloat) -> CGRect {
        let height = Self.lineHeight * scale
        return CGRect(x: x, y: CGFloat(line) * (height + Self.lineSpacing), width: width, height: height)
    }
}
