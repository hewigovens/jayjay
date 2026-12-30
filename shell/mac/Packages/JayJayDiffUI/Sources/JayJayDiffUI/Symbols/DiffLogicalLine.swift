import Foundation
import JayJayCore

/// A source line put back together from the rows side by side wraps it into, which can split a name.
struct DiffLogicalLine {
    let source: DiffSourceLine
    let spans: [DiffSpan]
    let text: String
    private var rows: [(start: Int, offset: Int, length: Int)] = []

    @MainActor
    init?(at characterIndex: Int, in container: DiffTextContainerView) {
        let locations = container.viewportLineLocations
        let index = container.viewportLineIndex(atOrAfter: characterIndex)
        guard locations.indices.contains(index),
              NSLocationInRange(characterIndex, locations[index].characterRange),
              let source = locations[index].sourceLine
        else { return nil }
        var first = index
        while first > 0, locations[first - 1].sourceLine == source {
            first -= 1
        }
        let rows = locations[first...].prefix { $0.sourceLine == source }
        self.source = source
        spans = rows.flatMap(\.spans)
        text = spans.map(\.text).joined()
        var offset = 0
        for row in rows {
            let length = row.spans.reduce(0) { $0 + $1.text.utf16.count }
            self.rows.append((row.characterRange.location, offset, length))
            offset += length
        }
    }

    func offset(of characterIndex: Int) -> Int? {
        rows.first { characterIndex >= $0.start && characterIndex < $0.start + $0.length }
            .map { characterIndex - $0.start + $0.offset }
    }

    /// Includes the line break of each row the range wraps across.
    func characterRange(of range: NSRange) -> NSRange {
        let start = characterIndex(of: range.location)
        return NSRange(location: start, length: characterIndex(of: NSMaxRange(range) - 1) + 1 - start)
    }

    private func characterIndex(of offset: Int) -> Int {
        let row = rows.last { $0.offset <= offset && $0.length > 0 } ?? rows[0]
        return row.start + offset - row.offset
    }
}
