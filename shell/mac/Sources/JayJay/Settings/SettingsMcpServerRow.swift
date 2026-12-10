import JayJayCore
import SwiftUI

struct SettingsMcpServerRow: View {
    @State private var setups: [McpClientSetup] = []
    @State private var hint: String?
    @State private var error: String?

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 4) {
                SettingsLabel(.mcpServer, icon: "server.rack")
                Text(error ?? hint ?? Localized.Settings.mcpServerDetail)
                    .font(.system(size: 11))
                    .foregroundStyle(error == nil ? AnyShapeStyle(.secondary) : AnyShapeStyle(.red))
            }
            Spacer()
            Menu(Localized.Settings.mcpCopySetup) {
                ForEach(setups, id: \.id) { setup in
                    Button(setup.name) { copy(setup) }
                }
            }
            .fixedSize()
            .disabled(setups.isEmpty)
            .accessibilityIdentifier(AID.Settings.mcpCopySetup)
        }
        .task {
            do {
                setups = try mcpClientSetups()
            } catch {
                self.error = error.friendlyDescription
            }
        }
    }

    private func copy(_ setup: McpClientSetup) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(setup.snippet, forType: .string)
        let hint = setup.configFile.map(Localized.Settings.mcpCopiedConfig(file:)) ?? Localized.Settings.mcpCopiedCommand
        self.hint = hint
        AccessibilityNotification.Announcement(hint).post()
    }
}
