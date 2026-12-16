import JayJayCore
import SwiftUI

struct SettingsDiffPage: View {
    @Environment(AppSettings.self) private var settings

    var body: some View {
        Form {
            Section(Localized.Settings.display) {
                Toggle(isOn: Binding(
                    get: { settings.sideBySideDiff },
                    set: { settings.sideBySideDiff = $0 }
                )) {
                    SettingsLabel(.sideBySide, icon: "rectangle.split.2x1")
                }
                Toggle(isOn: Binding(
                    get: { settings.showAllFileDiffs },
                    set: { settings.showAllFileDiffs = $0 }
                )) {
                    SettingsLabel(.showAllFileDiffs, icon: "rectangle.grid.1x2")
                }
                Toggle(isOn: Binding(
                    get: { settings.syntaxAwareDiff },
                    set: { settings.syntaxAwareDiff = $0 }
                )) {
                    SettingsLabel(.syntaxAwareDiff, icon: "chevron.left.forwardslash.chevron.right")
                }
                .accessibilityIdentifier(AID.Settings.syntaxAwareDiff)
                Toggle(isOn: Binding(
                    get: { settings.ignoreWhitespace },
                    set: { settings.ignoreWhitespace = $0 }
                )) {
                    SettingsLabel(.ignoreWhitespace, icon: "space")
                }
                Toggle(isOn: Binding(
                    get: { settings.treeFileList },
                    set: { settings.treeFileList = $0 }
                )) {
                    SettingsLabel(.treeView, icon: "list.bullet.indent")
                }
                Toggle(isOn: Binding(
                    get: { settings.hideReviewedFiles },
                    set: { settings.hideReviewedFiles = $0 }
                )) {
                    SettingsLabel(.hideReviewed, icon: "eye.slash")
                }
                .accessibilityLabel(Localized.Settings.hideReviewed)
                .accessibilityIdentifier(AID.Settings.hideReviewedFiles)
                Toggle(isOn: Binding(
                    get: { settings.autoExpandDescription },
                    set: { settings.autoExpandDescription = $0 }
                )) {
                    SettingsLabel(.autoExpand, icon: "arrow.up.and.line.horizontal.and.arrow.down")
                }
            }

            Section(Localized.Settings.lfsAndSubmodules) {
                Toggle(isOn: Binding(
                    get: { settings.hideGitLfsDiffs },
                    set: { settings.hideGitLfsDiffs = $0 }
                )) {
                    SettingsLabel(.hideLfs, icon: "externaldrive")
                }
                Toggle(isOn: Binding(
                    get: { settings.showGitSubmoduleChanges },
                    set: { settings.showGitSubmoduleChanges = $0 }
                )) {
                    SettingsLabel(.showSubmoduleChanges, icon: "square.stack.3d.up")
                }
            }
        }
        .formStyle(.grouped)
    }
}
