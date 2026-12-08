import JayJayCore
import SwiftUI

struct ThemeSection: View {
    @Environment(AppSettings.self) private var settings
    @Environment(\.colorScheme) private var colorScheme
    @State private var editedScheme: ColorScheme?
    @FocusState private var themeListFocused: Bool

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
                SettingsLabel(Localized.Settings.theme, icon: "paintpalette")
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
                SettingsLabel(Localized.Settings.wallpaperTint, icon: "rectangle.fill")
                Text(
                    settings.usesDefaultDarkColorTheme
                        ? Localized.Settings.wallpaperTintDetail
                        : Localized.Settings.wallpaperTintUnavailable(
                            theme: defaultDarkThemeName
                        )
                )
            }
            .disabled(!settings.usesDefaultDarkColorTheme)
        } header: {
            Text(Localized.Settings.colors)
        } footer: {
            Text(isEditingDark ? Localized.Settings.themeUsedDark : Localized.Settings.themeUsedLight)
        }
    }

    private func themeList(_ themes: [ColorTheme]) -> some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(themes, id: \.id) { theme in
                        themeRow(theme)
                            .overlay(alignment: .bottom) {
                                if theme.id != themes.last?.id {
                                    Divider().padding(.leading, 38).padding(.trailing, 8)
                                }
                            }
                            .id(theme.id)
                    }
                }
            }
            .frame(maxWidth: .infinity)
            .frame(height: 150)
            .clipShape(RoundedRectangle(cornerRadius: 4))
            .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(.separator))
            .focusable()
            .focused($themeListFocused)
            .accessibilityIdentifier(AID.Settings.themeList)
            .revealing(selectedThemeId.wrappedValue, again: nil, with: proxy)
            .onMoveCommand { direction in
                guard direction == .up || direction == .down,
                      let index = themes.firstIndex(where: { $0.id == selectedThemeId.wrappedValue })
                else { return }
                let next = index + (direction == .up ? -1 : 1)
                if themes.indices.contains(next) {
                    selectedThemeId.wrappedValue = themes[next].id
                }
            }
        }
    }

    private func themeRow(_ theme: ColorTheme) -> some View {
        let isSelected = theme.id == selectedThemeId.wrappedValue
        let isFocusedSelection = isSelected && themeListFocused
        return Button {
            themeListFocused = true
            selectedThemeId.wrappedValue = theme.id
        } label: {
            HStack(spacing: 8) {
                swatchTile(theme)
                Text(theme.name)
                    .lineLimit(1)
                Spacer(minLength: 0)
                if isSelected {
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(isFocusedSelection ? Color(nsColor: .alternateSelectedControlTextColor) : .accentColor)
                }
            }
            .foregroundStyle(isFocusedSelection ? Color(nsColor: .alternateSelectedControlTextColor) : .primary)
            .padding(.horizontal, 8)
            .frame(height: 24)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focusable(false)
        .background(
            isSelected
                ? Color(nsColor: themeListFocused ? .selectedContentBackgroundColor : .unemphasizedSelectedContentBackgroundColor)
                : .clear
        )
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .accessibilityIdentifier(AID.Settings.themeRow(theme.id))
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
