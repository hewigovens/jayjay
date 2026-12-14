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
        let width = max(before.size.width, after.size.width)
        let height = max(before.size.height, after.size.height)
        let scale = min(1, area.width / width, area.height / height)
        guard scale > 0 else { return }
        let frame = CGRect(x: area.midX - width * scale / 2, y: area.midY - height * scale / 2, width: width * scale, height: height * scale)
        func draw(_ image: NSImage, _ raster: CGImage) {
            let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
            context.interpolationQuality = size.width * magnification < CGFloat(raster.width) ? .high : .none
            context.draw(raster, in: CGRect(x: frame.minX, y: frame.maxY - size.height, width: size.width, height: size.height))
        }
        context.saveGState()
        defer { context.restoreGState() }
        if mode == .swipe {
            let (left, right) = visible.divided(atDistance: visible.width * fraction, from: .minXEdge)
            context.saveGState()
            context.clip(to: left)
            draw(before, old)
            context.restoreGState()
            context.clip(to: right)
            draw(after, new)
        } else {
            context.beginTransparencyLayer(auxiliaryInfo: nil)
            context.setAlpha(1 - fraction)
            draw(before, old)
            context.setBlendMode(.plusLighter)
            context.setAlpha(fraction)
            draw(after, new)
            context.endTransparencyLayer()
        }
    }
}
