import JayJayCore
import SwiftUI

/// One set of details in two shapes: a card with a line each at `columnWidth`, or aligned columns when wider. The diff actions end either one.
struct DetailsCardLayout: Layout {
    enum Role: LayoutValueKey {
        case item
        /// Shortens before the columns are given up.
        case person
        /// Starts a new line of columns.
        case leading
        /// Shares the line of the item before it.
        case summary
        /// Drawn around the card.
        case frame
        case actions

        static let defaultValue = Role.item

        var isValue: Bool {
            self == .item || self == .person || self == .leading
        }
    }

    struct Item {
        let role: Role
        let width: CGFloat
    }

    static let columnWidth: CGFloat = 340
    private static let padding = CGSize(width: 14, height: 8)
    private static let lineHeight: CGFloat = 20
    private static let lineSpacing: CGFloat = 2
    private static let summarySpacing: CGFloat = 12
    private static let actionsSpacing: CGFloat = 6

    let scale: CGFloat

    /// What the actions add under a card.
    var actionsHeight: CGFloat {
        Self.actionsSpacing + line
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache _: inout ()) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        let height = frames(items: items(subviews), width: width).map(\.maxY).max() ?? 0
        return CGSize(width: width, height: isCard(width: width) ? max(height, proposal.height ?? 0) : height)
    }

    func placeSubviews(in bounds: CGRect, proposal _: ProposedViewSize, subviews: Subviews, cache _: inout ()) {
        for (subview, frame) in zip(subviews, frames(items: items(subviews), width: bounds.width, height: bounds.height)) {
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

    /// One frame per item, each as tall as its line. The actions of a card go to the bottom of a taller `height`.
    func frames(items: [Item], width: CGFloat, height: CGFloat = 0) -> [CGRect] {
        isCard(width: width) ? cardFrames(items, width: width, height: height) : columnFrames(items, width: width)
    }

    private func isCard(width: CGFloat) -> Bool {
        width <= Self.columnWidth * scale + 0.5
    }

    private func cardFrames(_ items: [Item], width: CGFloat, height: CGFloat) -> [CGRect] {
        let lines = items.count { $0.role.isValue }
        let cardHeight = lineTop(lines) - Self.lineSpacing + 2 * Self.padding.height
        let room = width - 2 * Self.padding.width
        var next = 0
        return items.enumerated().map { index, item in
            switch item.role {
                case .item, .person, .leading:
                    let summary = summary(after: index, in: items).map { $0.width + Self.summarySpacing } ?? 0
                    next += 1
                    return cardFrame(x: 0, line: next - 1, width: min(item.width, room - summary))
                case .summary:
                    return cardFrame(x: room - item.width, line: next - 1, width: item.width)
                case .frame:
                    return CGRect(x: 0, y: 0, width: width, height: cardHeight)
                case .actions:
                    let top = max(cardHeight + Self.actionsSpacing, height - line)
                    return CGRect(x: max(0, width - item.width), y: top, width: min(item.width, width), height: line)
            }
        }
    }

    private func columnFrames(_ items: [Item], width: CGFloat) -> [CGRect] {
        let cells = items.indices.compactMap { index -> DetailsCell? in
            guard items[index].role.isValue else { return nil }
            let summary = summary(after: index, in: items).map { $0.width + Self.summarySpacing } ?? 0
            return DetailsCell(width: Float(items[index].width + summary), startsLine: items[index].role == .leading, canShorten: items[index].role == .person)
        }
        let actionsWidth = items.first { $0.role == .actions }?.width ?? 0
        let grid = detailsGrid(cells: cells, width: Float(width), actionsWidth: Float(actionsWidth), scale: Float(scale))
        let lastLine = Int(grid.positions.last?.line ?? 0)
        var next = 0
        var last = CGRect.zero
        return items.map { item in
            switch item.role {
                case .item, .person, .leading:
                    let position = grid.positions[next]
                    let x = grid.columnWidths.prefix(Int(position.column)).reduce(0) { $0 + $1 + grid.columnGap }
                    next += 1
                    last = frame(x: CGFloat(x), line: Int(position.line), width: min(item.width, CGFloat(grid.columnWidths[Int(position.column)])))
                case .summary:
                    last = CGRect(x: last.maxX + Self.summarySpacing, y: last.minY, width: item.width, height: line)
                case .frame:
                    return .zero
                case .actions:
                    let actionsLine = grid.actionsBeside ? lastLine : lastLine + 1
                    return frame(x: max(0, width - item.width), line: actionsLine, width: min(item.width, width))
            }
            return last
        }
    }

    private func summary(after index: Int, in items: [Item]) -> Item? {
        items.dropFirst(index + 1).first.flatMap { $0.role == .summary ? $0 : nil }
    }

    private func cardFrame(x: CGFloat, line: Int, width: CGFloat) -> CGRect {
        frame(x: x, line: line, width: width).offsetBy(dx: Self.padding.width, dy: Self.padding.height)
    }

    private func frame(x: CGFloat, line index: Int, width: CGFloat) -> CGRect {
        CGRect(x: x, y: lineTop(index), width: width, height: line)
    }

    private var line: CGFloat {
        Self.lineHeight * scale
    }

    private func lineTop(_ index: Int) -> CGFloat {
        CGFloat(index) * (line + Self.lineSpacing)
    }
}
