import AppKit
import JayJayCore

extension NSImage {
    var comparisonRaster: CGImage? {
        cgImage(forProposedRect: nil, context: nil, hints: nil)
    }
}

struct ImageComparison {
    let after: NSImage
    let mode: ImageDiffMode
    let fraction: CGFloat

    func draw(before: NSImage, in area: CGRect, visible: CGRect, magnification: CGFloat) {
        guard let context = NSGraphicsContext.current?.cgContext,
              let old = before.comparisonRaster,
              let new = after.comparisonRaster else { return }
        let width = CGFloat(max(old.width, new.width))
        let height = CGFloat(max(old.height, new.height))
        let scale = min(1, area.width / width, area.height / height)
        guard scale > 0 else { return }
        let frame = CGRect(x: area.midX - width * scale / 2, y: area.midY - height * scale / 2, width: width * scale, height: height * scale)
        func draw(_ image: CGImage) {
            let size = CGSize(width: CGFloat(image.width) * scale, height: CGFloat(image.height) * scale)
            context.draw(image, in: CGRect(x: frame.minX, y: frame.maxY - size.height, width: size.width, height: size.height))
        }
        context.saveGState()
        defer { context.restoreGState() }
        context.interpolationQuality = scale * magnification < 1 ? .high : .none
        if mode == .swipe {
            let (left, right) = visible.divided(atDistance: visible.width * fraction, from: .minXEdge)
            context.saveGState()
            context.clip(to: left)
            draw(old)
            context.restoreGState()
            context.clip(to: right)
            draw(new)
        } else {
            context.beginTransparencyLayer(auxiliaryInfo: nil)
            context.setAlpha(1 - fraction)
            draw(old)
            context.setBlendMode(.plusLighter)
            context.setAlpha(fraction)
            draw(new)
            context.endTransparencyLayer()
        }
    }
}
