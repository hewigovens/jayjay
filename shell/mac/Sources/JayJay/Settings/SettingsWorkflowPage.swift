import JayJayCore
import SwiftUI

struct SettingsWorkflowPage: View {
    @Environment(AppSettings.self) private var settings
    @Environment(NotificationManager.self) private var notifications

    var body: some View {
        Form {
            Section(Localized.Settings.confirmations) {
                Toggle(isOn: Binding(
                    get: { !settings.skipAbandonConfirmation },
                    set: { settings.skipAbandonConfirmation = !$0 }
                )) {
                    SettingsLabel(.confirmAbandon, icon: "trash")
                }
                .accessibilityIdentifier(AID.Settings.confirmAbandon)
                Toggle(isOn: Binding(
                    get: { !settings.skipWorkspaceDeleteConfirmation },
                    set: { settings.skipWorkspaceDeleteConfirmation = !$0 }
                )) {
                    SettingsLabel(.confirmWorkspaceDelete, icon: "folder.badge.minus")
                }
                .accessibilityIdentifier(AID.Settings.confirmWorkspaceDelete)
                Toggle(isOn: Binding(
                    get: { settings.confirmDragRebase },
                    set: { settings.confirmDragRebase = $0 }
                )) {
                    SettingsLabel(.confirmDragRebase, icon: "arrow.up.forward.app")
                }
            }

            Section {
                Toggle(isOn: Binding(
                    get: { settings.workspaceTabs },
                    set: { enabled in
                        settings.workspaceTabs = enabled
                        NSWindow.allowsAutomaticWindowTabbing = enabled
                    }
                )) {
                    SettingsLabel(.workspaceTabs, icon: "macwindow.stack")
                }
                .accessibilityIdentifier(AID.Settings.workspaceTabs)
            } header: {
                Text(Localized.Settings.repositoryWindows)
            } footer: {
                Text(Localized.Settings.workspaceTabsDetail)
            }

            Section {
                Toggle(isOn: Binding(
                    get: { settings.checksRemoteUpdates },
                    set: { enabled in
                        settings.checksRemoteUpdates = enabled
                        if enabled, settings.notificationsEnabled {
                            Task { await notifications.requestAuthorizationIfNeeded() }
                        }
                    }
                )) {
                    SettingsLabel(.checkRemoteUpdates, icon: "dot.radiowaves.left.and.right")
                }
                .accessibilityIdentifier(AID.Settings.checkRemoteUpdates)
            } header: {
                Text(Localized.Settings.remotes)
            } footer: {
                Text(Localized.Settings.checkRemoteUpdatesDetail)
            }

            Section {
                Toggle(isOn: Binding(
                    get: { settings.notificationsEnabled },
                    set: { enabled in
                        settings.notificationsEnabled = enabled
                        if enabled {
                            Task { await notifications.requestAuthorizationIfNeeded() }
                        }
                    }
                )) {
                    SettingsLabel(.notifyBackgroundEvents, icon: "bell.badge")
                }
                if settings.notificationsEnabled, notifications.authorizationStatus == .denied {
                    HStack {
                        Text(Localized.Settings.notificationsDisabledInSystem)
                            .foregroundStyle(.secondary)
                        Spacer()
                        Button(Localized.Settings.openSystemSettings) {
                            notifications.openSystemSettings()
                        }
                    }
                }
            } header: {
                Text(Localized.Settings.notifications)
            } footer: {
                Text(Localized.Settings.notifyBackgroundEventsDetail)
            }
        }
        .formStyle(.grouped)
        .task { await notifications.refreshAuthorizationStatus() }
    }
}
