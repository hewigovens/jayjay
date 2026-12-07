import JayJayCore
import SwiftUI

struct SettingsWorkflowPage: View {
    @Environment(AppSettings.self) private var settings

    var body: some View {
        Form {
            Section(Localized.Settings.confirmations) {
                Toggle(isOn: Binding(
                    get: { !settings.skipAbandonConfirmation },
                    set: { settings.skipAbandonConfirmation = !$0 }
                )) {
                    SettingsLabel(Localized.Settings.confirmAbandon, icon: "trash")
                }
                .accessibilityIdentifier(AID.Settings.confirmAbandon)
                Toggle(isOn: Binding(
                    get: { !settings.skipWorkspaceDeleteConfirmation },
                    set: { settings.skipWorkspaceDeleteConfirmation = !$0 }
                )) {
                    SettingsLabel(Localized.Settings.confirmWorkspaceDelete, icon: "folder.badge.minus")
                }
                .accessibilityIdentifier(AID.Settings.confirmWorkspaceDelete)
                Toggle(isOn: Binding(
                    get: { settings.confirmDragRebase },
                    set: { settings.confirmDragRebase = $0 }
                )) {
                    SettingsLabel(Localized.Settings.confirmDragRebase, icon: "arrow.up.forward.app")
                }
            }

            Section {
                Toggle(isOn: Binding(
                    get: { settings.checksRemoteUpdates },
                    set: { settings.checksRemoteUpdates = $0 }
                )) {
                    SettingsLabel(Localized.Settings.checkRemoteUpdates, icon: "dot.radiowaves.left.and.right")
                }
                .accessibilityIdentifier(AID.Settings.checkRemoteUpdates)
            } header: {
                Text(Localized.Settings.remotes)
            } footer: {
                Text(Localized.Settings.checkRemoteUpdatesDetail)
            }
        }
        .formStyle(.grouped)
    }
}
