import JayJayCore
import SwiftUI

struct SymbolPanelView: View {
    static let size = NSSize(width: 680, height: 460)
    private static let listHeight: CGFloat = 170

    let lookup: SymbolLookup
    let actions: SymbolFinder.Actions
    let onDismiss: () -> Void

    @FocusState private var isFocused: Bool
    @Environment(AppSettings.self) private var settings
    @Environment(\.appThemes) private var appThemes
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            if let errorMessage = lookup.errorMessage {
                message(errorMessage)
            } else if lookup.search != nil, lookup.selected == nil {
                message(Localized.Diff.symbolNotDefined(name: lookup.symbol))
            } else if let search = lookup.search {
                results(search)
                    .frame(height: Self.listHeight)
                Divider()
                preview
            } else {
                LoadingStatus(label: Localized.Diff.symbolLookingFor(name: lookup.symbol))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(appThemes.colors(for: colorScheme).readingBackground)
        .clipShape(RoundedRectangle(cornerRadius: 12))
        .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(.separator) }
        .focusable()
        .focused($isFocused)
        .focusEffectDisabled()
        .paletteKeyNavigation(onMove: lookup.move, onEscape: onDismiss)
        .onKeyPress(.return) {
            guard let selected = lookup.selected, isInDiff(selected) else { return .ignored }
            jump(to: selected)
            return .handled
        }
        .onAppear { isFocused = true }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AID.Diff.symbolPanel)
    }

    private var header: some View {
        HStack(spacing: 8) {
            Text(lookup.symbol)
                .jayjayFont(12, weight: .semibold, design: .monospaced)
                .lineLimit(1)
                .truncationMode(.middle)
            Spacer(minLength: 8)
            if let selected = lookup.selected {
                if selected.isInWorkingCopy, let onOpenInEditor = actions.onOpenInEditor {
                    Button(Localized.Menu.openIn(app: settings.externalEditor.title)) {
                        onDismiss()
                        onOpenInEditor(selected)
                    }
                    .accessibilityIdentifier(AID.Diff.symbolOpenInEditor)
                }
                if isInDiff(selected) {
                    Button(Localized.Diff.symbolShowInDiff) { jump(to: selected) }
                        .accessibilityIdentifier(AID.Diff.symbolShowInDiff)
                }
            }
        }
        .buttonStyle(.bordered)
        .controlSize(.small)
        .padding(.horizontal, 12)
        .frame(height: 40)
    }

    private func results(_ search: SymbolSearch) -> some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    sectionTitle(Localized.Diff.symbolDefinitions, count: search.definitions.count)
                    if search.definitions.isEmpty {
                        Text(Localized.Diff.symbolNotDefined(name: lookup.symbol))
                            .jayjayFont(11)
                            .foregroundStyle(.secondary)
                            .padding(.horizontal, 12)
                            .frame(height: 24)
                    }
                    rows(search.definitions, startingAt: 0)
                    if !search.references.isEmpty {
                        sectionTitle(Localized.Diff.symbolReferences, count: search.references.count)
                        rows(search.references, startingAt: search.definitions.count)
                    }
                }
                .padding(.bottom, 6)
            }
            .onChange(of: lookup.selectedIndex) { _, index in proxy.scrollTo(index) }
        }
    }

    private func sectionTitle(_ title: String, count: Int) -> some View {
        HStack(spacing: 5) {
            Text(title)
            Text(count.formatted()).fontWeight(.regular)
        }
        .jayjayFont(11, weight: .semibold)
        .foregroundStyle(.secondary)
        .padding(.horizontal, 12)
        .padding(.top, 8)
        .padding(.bottom, 3)
    }

    private func rows(_ locations: [SymbolLocation], startingAt start: Int) -> some View {
        ForEach(locations.indices, id: \.self) { offset in
            let location = locations[offset]
            SymbolRow(location: location, isSelected: lookup.selectedIndex == start + offset) {
                lookup.selectedIndex = start + offset
            }
            .simultaneousGesture(TapGesture(count: 2).onEnded {
                if isInDiff(location) { jump(to: location) }
            })
            .id(start + offset)
        }
    }

    @ViewBuilder
    private var preview: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let selected = lookup.selected {
                FilePathLabel(path: selected.path, size: 11)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                if let preview = lookup.previews[selected.path] {
                    CodeTextView(
                        path: selected.path,
                        text: .constant(preview.text),
                        isEditable: false,
                        accessibilityIdentifier: AID.Diff.symbolPreview,
                        preparedText: preview.text,
                        preparedHighlightedLines: preview.highlightedLines,
                        initialLine: selected.line,
                        showsLineNumbers: true
                    )
                    .id("\(selected.path):\(selected.line)")
                }
            }
            Spacer(minLength: 0)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .task(id: lookup.selected?.path) {
            if let path = lookup.selected?.path {
                await lookup.loadPreview(of: path)
            }
        }
    }

    private func message(_ text: String) -> some View {
        Text(text)
            .jayjayFont(12)
            .foregroundStyle(.secondary)
            .multilineTextAlignment(.center)
            .padding()
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func isInDiff(_ location: SymbolLocation) -> Bool {
        actions.shownPaths.contains(location.path)
    }

    private func jump(to location: SymbolLocation) {
        onDismiss()
        actions.onJump(location)
    }
}

private struct SymbolRow: View {
    let location: SymbolLocation
    let isSelected: Bool
    let onSelect: () -> Void

    @State private var isHovered = false

    var body: some View {
        Button(action: onSelect) {
            HStack(spacing: 6) {
                Text(verbatim: location.isAdded ? "+" : "")
                    .foregroundStyle(.green)
                    .frame(width: 10)
                    .accessibilityLabel(location.isAdded ? Localized.Diff.symbolAdded : "")
                Text(location.text)
                    .truncationMode(.tail)
                Spacer(minLength: 12)
                Text(place)
                    .foregroundStyle(.secondary)
                    .layoutPriority(1)
            }
            .jayjayFont(11, design: .monospaced)
            .lineLimit(1)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 24, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        .background(
            RoundedRectangle(cornerRadius: 6)
                .fill(isSelected ? Color.accentColor.opacity(0.15) : isHovered ? Color.primary.opacity(0.08) : .clear)
                .padding(.horizontal, 6)
        )
        .help(location.path)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .accessibilityIdentifier(AID.Diff.symbolRow(path: location.path, line: location.line))
    }

    private var place: String {
        let name = location.path.split(separator: "/").last ?? ""
        let line = "\(name):\(location.line)"
        return location.container.map { "\($0)  \(line)" } ?? line
    }
}
