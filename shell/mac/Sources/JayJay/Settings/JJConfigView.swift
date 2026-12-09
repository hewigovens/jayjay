import AppKit
import JayJayCore
import SwiftUI

struct JJConfigView: View {
    @Environment(AppSettings.self) private var settings
    let config: SettingsSnapshot<JjConfigSnapshot>
    @State private var identity: UserIdentity?
    @State private var isEditingIdentity = false

    var body: some View {
        Section {
            HStack {
                if let identity {
                    Text(identity.label)
                        .textSelection(.enabled)
                } else {
                    Text(Localized.Settings.identityNotSetUp)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button(identity == nil ? Localized.Common.setUpEllipsis : Localized.Common.editEllipsis) { isEditingIdentity = true }
                    .accessibilityIdentifier(AID.Settings.identitySetUp)
            }
        } header: {
            Text(SettingsItem.identity.title).settingsAnchor(.identity)
        }
        .task { identity = await UserIdentity.configured() }
        .identitySetup($identity, isPresented: $isEditingIdentity) {
            await config.reload { JjConfigSnapshot.load() }
        }
        Group {
            if let snapshot = config.value {
                switch snapshot {
                    case .missing:
                        emptyState(Localized.Settings.configNotFound)
                    case let .failed(path, message):
                        if !path.isEmpty {
                            Section {
                                configPathRow(path: path)
                            }
                        }
                        emptyState(message)
                    case let .found(path, sections):
                        Section {
                            configPathRow(path: path)
                        }
                        ForEach(sections, id: \.name) { section in
                            Section(section.name) {
                                ForEach(section.entries, id: \.key) { entry in
                                    configRow(key: entry.key, value: entry.value, icon: entry.icon)
                                }
                            }
                            .id(section.name)
                        }
                }
            } else {
                LoadingStatus(label: Localized.Settings.loadingConfig)
                    .frame(maxWidth: .infinity, minHeight: 80)
            }
        }
        .task { await config.load { JjConfigSnapshot.load() } }
    }

    private func emptyState(_ message: String) -> some View {
        Section {
            Text(message)
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, minHeight: 80, alignment: .center)
                .accessibilityIdentifier(AID.Settings.jjConfigMissing)
        }
    }

    private func configPathRow(path: String) -> some View {
        HStack {
            Text(path)
                .font(.system(size: 11, design: .monospaced))
                .foregroundStyle(.secondary)
                .textSelection(.enabled)
                .accessibilityIdentifier(AID.Settings.jjConfigPath)
            Spacer()
            Button(Localized.Common.open) {
                if !settings.openInEditor(absolutePath: path) {
                    NSWorkspace.shared.open(URL(fileURLWithPath: path))
                }
            }
            .controlSize(.small)
        }
    }

    private func configRow(key: String, value: String, icon: String) -> some View {
        HStack {
            HStack(spacing: 6) {
                Image(systemName: icon)
                    .frame(width: 16, alignment: .center)
                    .foregroundStyle(.secondary)
                Text(key)
            }
            Spacer()
            Text(value)
                .font(.system(size: 12, design: .monospaced))
                .foregroundStyle(.secondary)
                .textSelection(.enabled)
                .lineLimit(1)
                .truncationMode(.middle)
        }
    }
}
