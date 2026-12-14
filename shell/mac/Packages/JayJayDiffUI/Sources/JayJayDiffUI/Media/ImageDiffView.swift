import AppKit
import JayJayCore
import SwiftUI

public extension DiffPreview {
    var imagePath: String? {
        if case let .image(path) = self {
            return path
        }
        return nil
    }
}

public struct ImageDiffView: View {
    public let oldPath: String?
    public let newPath: String?
    public let hunkType: HunkType
    public let mode: ImageDiffMode

    @State private var loaded: LoadedImages?
    @State private var swipe: CGFloat = 0.5
    @State private var opacity: CGFloat = 0.5
    @State private var splitFraction: CGFloat = 0.5
    @State private var zoomSync = ImageZoomSync()

    public init(oldPath: String?, newPath: String?, hunkType: HunkType, mode: ImageDiffMode = .sideBySide) {
        self.oldPath = oldPath
        self.newPath = newPath
        self.hunkType = hunkType
        self.mode = mode
    }

    public static func comparesSides(hunkType: HunkType, oldPath: String?, newPath: String?) -> Bool {
        switch hunkType {
            case .modified:
                return true
            case .renamed, .copied:
                guard let oldPath, let newPath else { return false }
                // Previews are named by content digest, so a rename or copy with equal stems kept its bytes.
                return Self.digest(oldPath) != Self.digest(newPath)
            case .added, .removed:
                return false
        }
    }

    private static func digest(_ path: String) -> String {
        URL(fileURLWithPath: path).deletingPathExtension().lastPathComponent
    }

    private var comparesSides: Bool {
        Self.comparesSides(hunkType: hunkType, oldPath: oldPath, newPath: newPath)
    }

    public var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .task(id: paths) { await loadImages() }
    }

    private var paths: [String?] {
        [oldPath, newPath]
    }

    private var oldImage: NSImage? {
        loaded?.paths == paths ? loaded?.old : nil
    }

    private var newImage: NSImage? {
        loaded?.paths == paths ? loaded?.new : nil
    }

    @ViewBuilder
    private var content: some View {
        switch hunkType {
            case .added:
                imagePane(
                    image: newImage,
                    path: newPath,
                    label: Localized.Diff.added,
                    tint: .green,
                    showsLabel: false
                )
                .padding(16)
            case .removed:
                imagePane(
                    image: oldImage,
                    path: oldPath,
                    label: Localized.Diff.removed,
                    tint: .red,
                    showsLabel: false
                )
                .padding(16)
            case .renamed where !comparesSides:
                imagePane(
                    image: newImage,
                    path: newPath,
                    label: Localized.Diff.renamed,
                    tint: .blue,
                    showsLabel: false
                )
                .padding(16)
            case .copied where !comparesSides:
                imagePane(
                    image: newImage,
                    path: newPath,
                    label: Localized.Diff.copied,
                    tint: .green,
                    showsLabel: false
                )
                .padding(16)
            case .modified, .renamed, .copied:
                Group {
                    if mode != .sideBySide, let oldImage, let newImage {
                        overlay(oldImage, newImage)
                    } else {
                        split
                    }
                }
                .padding(16)
        }
    }

    private var split: some View {
        GeometryReader { geometry in
            let width = max(0, geometry.size.width - ImageDiffDivider.width)
            HStack(spacing: 0) {
                imagePane(image: oldImage, path: oldPath, label: Localized.Diff.before, tint: .red)
                    .frame(width: width * splitFraction)
                ImageDiffDivider(fraction: $splitFraction, availableWidth: width)
                imagePane(image: newImage, path: newPath, label: Localized.Diff.after, tint: .green)
                    .frame(width: width * (1 - splitFraction))
            }
        }
    }

    private func overlay(_ before: NSImage, _ after: NSImage) -> some View {
        VStack(spacing: 8) {
            HStack {
                Text(Localized.Diff.before)
                metadata(for: before, path: oldPath)
                Spacer()
                Text(Localized.Diff.after)
                metadata(for: after, path: newPath)
            }
            .font(.caption)
            if mode == .onionSkin {
                Slider(value: $opacity, in: 0 ... 1) {
                    Text(Localized.Diff.imageOpacity)
                }
                .accessibilityValue(Text(opacity, format: .percent.precision(.fractionLength(0))))
            }
            ZStack {
                CheckerboardBackground()
                ZoomableImage(
                    image: before,
                    accessibilityLabel: mode.label,
                    comparison: ImageComparison(after: after, mode: mode, fraction: mode == .swipe ? swipe : opacity)
                )
                if mode == .swipe {
                    GeometryReader { geometry in
                        ImageDiffDivider(fraction: $swipe, availableWidth: geometry.size.width, overlay: true)
                            .offset(x: geometry.size.width * swipe - ImageDiffDivider.width / 2)
                    }
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 10))
        }
    }

    private func imagePane(
        image: NSImage?,
        path: String?,
        label: String,
        tint: Color,
        showsLabel: Bool = true
    ) -> some View {
        VStack(spacing: 8) {
            if showsLabel {
                Text(label)
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(tint)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 3)
                    .background(tint.opacity(0.12), in: Capsule())
            }

            ZStack {
                CheckerboardBackground()
                if let image {
                    ZoomableImage(
                        image: image,
                        accessibilityLabel: Localized.Diff.imageLabel(side: label),
                        sync: comparesSides ? zoomSync : nil
                    )
                } else if path == nil {
                    Text("—")
                        .foregroundStyle(.secondary)
                } else {
                    ProgressView()
                        .controlSize(.small)
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .stroke(Color.primary.opacity(0.12), lineWidth: 1)
            )

            metadata(for: image, path: path)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    @ViewBuilder
    private func metadata(for image: NSImage?, path: String?) -> some View {
        if let image, let path {
            let pixelSize = ImageDiffView.pixelSize(of: image)
            let fileSize = ImageDiffView.fileSize(at: path)
            Text("\(pixelSize) · \(fileSize)")
                .font(.system(size: 10, design: .monospaced))
                .foregroundStyle(.secondary)
                .lineLimit(1)
        } else {
            Text(" ")
                .font(.system(size: 10))
        }
    }

    private func loadImages() async {
        let paths = paths
        async let old = loadImage(at: oldPath)
        async let new = loadImage(at: newPath)
        let (loadedOld, loadedNew) = await (old, new)
        guard !Task.isCancelled else { return }
        loaded = LoadedImages(paths: paths, old: loadedOld, new: loadedNew)
    }

    nonisolated private func loadImage(at path: String?) async -> NSImage? {
        guard let path else { return nil }
        return await Task.detached { NSImage(contentsOfFile: path) }.value
    }

    private static func pixelSize(of image: NSImage) -> String {
        if let rep = image.representations.first {
            return "\(rep.pixelsWide)×\(rep.pixelsHigh) px"
        }
        return "\(Int(image.size.width))×\(Int(image.size.height)) pt"
    }

    private static func fileSize(at path: String) -> String {
        let bytes = (try? FileManager.default.attributesOfItem(atPath: path)[.size] as? Int) ?? 0
        return ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
    }
}

private struct LoadedImages {
    let paths: [String?]
    let old: NSImage?
    let new: NSImage?
}

/// 10pt checkerboard so transparent PNGs are obvious.
private struct CheckerboardBackground: View {
    var body: some View {
        Canvas { context, size in
            let tile: CGFloat = 10
            let dark = Color.primary.opacity(0.08)
            let light = Color.primary.opacity(0.02)
            context.fill(Path(CGRect(origin: .zero, size: size)), with: .color(light))
            var y: CGFloat = 0
            var row = 0
            while y < size.height {
                var x: CGFloat = (row % 2 == 0) ? 0 : tile
                while x < size.width {
                    let rect = CGRect(x: x, y: y, width: tile, height: tile)
                    context.fill(Path(rect), with: .color(dark))
                    x += tile * 2
                }
                y += tile
                row += 1
            }
        }
    }
}
