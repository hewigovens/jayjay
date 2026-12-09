import JayJayCore
import SwiftUI

struct ThemeSection: View {
    @Environment(AppSettings.self) private var settings
    @Environment(\.colorScheme) private var colorScheme
    @State private var editedScheme: ColorScheme?
    @State private var gridFocus = ThemeGridFocus.Target()
    @State private var themeListFocused = false

    private var activeScheme: ColorScheme {
        editedScheme ?? colorScheme
    }

    private var isEditingDark: Bool {
        activeScheme == .dark
    }

    /// Theme names are localized, so they resolve again whenever the language changes.
    private var localizedThemes: [ColorTheme] {
        _ = settings.language
        return colorThemes()
    }

    private var selectedThemeId: Binding<String> {
        Binding(
            get: { isEditingDark ? settings.darkColorTheme.id : settings.lightColorTheme.id },
            set: { id in
                if isEditingDark {
                    settings.diffPaletteDark = id
                } else {
                    settings.diffPaletteLight = id
                }
            }
        )
    }

    var body: some View {
        let allThemes = localizedThemes
        let themes = allThemes.filter { $0.isDark == isEditingDark }
        let defaultDarkThemeName = allThemes.first { $0.id == AppSettings.defaultDarkColorThemeId }?.name ?? ""
        return Section {
            Picker(selection: Binding(
                get: { activeScheme },
                set: { editedScheme = $0 }
            )) {
                Text(Localized.Settings.appearanceLight).tag(ColorScheme.light)
                Text(Localized.Settings.appearanceDark).tag(ColorScheme.dark)
            } label: {
                SettingsLabel(.theme, icon: "paintpalette")
            }
            .pickerStyle(.segmented)
            .accessibilityIdentifier(AID.Settings.themeSide)

            VStack(alignment: .leading, spacing: 8) {
                themeList(themes)
                ThemePreview(scheme: activeScheme)
            }
            .padding(.vertical, 4)

            Toggle(isOn: Binding(
                get: { settings.effectiveTintWindowWithWallpaper },
                set: { settings.tintWindowWithWallpaper = $0 }
            )) {
                SettingsLabel(.wallpaperTint, icon: "rectangle.fill")
                Text(
                    settings.usesDefaultDarkColorTheme
                        ? Localized.Settings.wallpaperTintDetail
                        : Localized.Settings.wallpaperTintUnavailable(
                            theme: defaultDarkThemeName
                        )
                )
            }
            .disabled(!settings.usesDefaultDarkColorTheme)
            .accessibilityIdentifier(AID.Settings.wallpaperTint)
        } header: {
            Text(Localized.Settings.colors)
        } footer: {
            Text(isEditingDark ? Localized.Settings.themeUsedDark : Localized.Settings.themeUsedLight)
        }
    }

    private static let gridColumns = 2

    private func themeList(_ themes: [ColorTheme]) -> some View {
        LazyVGrid(
            columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: Self.gridColumns),
            spacing: 6
        ) {
            ForEach(themes, id: \.id) { theme in
                themeTile(theme)
            }
        }
        .background(ThemeGridFocus(target: gridFocus, isFocused: $themeListFocused) { direction in
            moveSelection(direction, in: themes)
        })
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AID.Settings.themeList)
    }

    private func moveSelection(_ direction: MoveCommandDirection, in themes: [ColorTheme]) {
        guard let index = themes.firstIndex(where: { $0.id == selectedThemeId.wrappedValue }) else { return }
        let step = switch direction {
            case .left: -1
            case .right: 1
            case .up: -Self.gridColumns
            case .down: Self.gridColumns
            @unknown default: 0
        }
        if themes.indices.contains(index + step) {
            selectedThemeId.wrappedValue = themes[index + step].id
        }
    }

    private func themeTile(_ theme: ColorTheme) -> some View {
        let isSelected = theme.id == selectedThemeId.wrappedValue
        let shape = RoundedRectangle(cornerRadius: 6, style: .continuous)
        return HStack(spacing: 8) {
            swatchTile(theme)
            Text(theme.name)
                .lineLimit(1)
            Spacer(minLength: 0)
            if isSelected {
                Image(systemName: "checkmark")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(.tint)
            }
        }
        .padding(.horizontal, 8)
        .frame(height: 30)
        .background(isSelected ? AnyShapeStyle(.tint.opacity(0.12)) : AnyShapeStyle(.quaternary.opacity(0.5)), in: shape)
        .overlay(
            shape.strokeBorder(
                isSelected ? AnyShapeStyle(.tint) : AnyShapeStyle(.separator),
                lineWidth: isSelected && themeListFocused ? 2 : 1
            )
        )
        .contentShape(shape)
        .onTapGesture { select(theme) }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isSelected ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { select(theme) }
        .accessibilityIdentifier(AID.Settings.themeRow(theme.id))
    }

    private func select(_ theme: ColorTheme) {
        gridFocus.focus()
        selectedThemeId.wrappedValue = theme.id
    }

    private func swatchTile(_ theme: ColorTheme) -> some View {
        HStack(spacing: 2) {
            swatchBar(theme.repo.graphLine)
            swatchBar(theme.colors.gutterAddedFg)
            swatchBar(theme.colors.gutterRemovedFg)
        }
        .frame(width: 22, height: 16)
        .background(Color(rgb: theme.seed.background), in: RoundedRectangle(cornerRadius: 4, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 4, style: .continuous)
                .stroke(Color.primary.opacity(0.18), lineWidth: 1)
        )
    }

    private func swatchBar(_ rgb: UInt32) -> some View {
        RoundedRectangle(cornerRadius: 1, style: .continuous)
            .fill(Color(rgb: rgb))
            .frame(width: 3, height: 10)
    }
}
