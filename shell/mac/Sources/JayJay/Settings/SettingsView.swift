import JayJayCore
import SwiftUI

struct SettingsView: View {
    @Environment(ShortcutStore.self) private var shortcuts
    @ObservedObject var updater: SparkleUpdater
    let windowManager: RepoWindowManager
    @AppStorage(AppSettings.settingsPageKey) private var selection = SettingsPage.appearance
    @State private var query = ""
    @State private var openedItem: SettingsItem?
    @State private var revealed: SettingsItem?
    @State private var toolAvailability = SettingsSnapshot<[AiProvider: Bool]>()
    @State private var cliDiagnostics = SettingsSnapshot<[String: CliStatus]>()
    @State private var forgeLogins = SettingsSnapshot<[RepoHost: HostLogin]>()
    @State private var jjConfig = SettingsSnapshot<JjConfigSnapshot>()

    private var currentDestination: SettingsDestination {
        openedItem.map(SettingsDestination.item) ?? .page(selection)
    }

    private var sidebarSelection: Binding<SettingsDestination?> {
        Binding(get: { currentDestination }, set: { open($0) })
    }

    var body: some View {
        let destinations = SettingsDestination.matching(query)
        return NavigationSplitView(columnVisibility: .constant(.all)) {
            ScrollViewReader { proxy in
                List(destinations, selection: sidebarSelection) { destination in
                    sidebarRow(destination)
                }
                .onChange(of: currentDestination) { proxy.scrollTo(currentDestination) }
            }
            .listStyle(.sidebar)
            .overlay {
                if destinations.isEmpty {
                    Text(Localized.Repo.noMatches)
                        .foregroundStyle(.secondary)
                }
            }
            .accessibilityIdentifier(AID.Settings.sidebar)
            .safeAreaInset(edge: .top, spacing: 0) {
                FilterField(
                    text: $query,
                    placeholder: Localized.Settings.search,
                    accessibilityIdentifier: AID.Settings.search,
                    onMove: { offset in
                        open(offsetBy: offset, in: destinations)
                        return true
                    },
                    onSubmit: { open(offsetBy: 0, in: destinations) },
                    onCancel: {
                        if query.isEmpty {
                            NSApp.keyWindow?.close()
                        } else {
                            query = ""
                        }
                    }
                )
                .padding(.horizontal, 10)
                .padding(.bottom, 6)
            }
            .navigationSplitViewColumnWidth(min: 230, ideal: 230, max: 280)
            .toolbar(removing: .sidebarToggle)
            .onChange(of: query) { openedItem = nil }
            .onChange(of: selection) {
                if openedItem?.page != selection {
                    openedItem = nil
                }
            }
        } detail: {
            ScrollViewReader { proxy in
                detail
                    .environment(\.revealedSettingsItem, revealed)
                    .navigationTitle(selection.title)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .task(id: revealed) {
                        guard let revealed else { return }
                        proxy.scrollTo(revealed, anchor: .center)
                        try? await Task.sleep(for: .seconds(1.5))
                        guard !Task.isCancelled else { return }
                        withAnimation(.easeOut(duration: 0.4)) { self.revealed = nil }
                    }
            }
        }
        .frame(minWidth: 760, idealWidth: 800, minHeight: 500, idealHeight: 560)
        .onExitCommand { NSApp.keyWindow?.close() }
    }

    private func open(_ destination: SettingsDestination?) {
        guard let destination else { return }
        selection = destination.page
        openedItem = destination.item
        revealed = destination.item
    }

    /// Without a listed selection, the first row is opened, or the last when moving up.
    private func open(offsetBy offset: Int, in destinations: [SettingsDestination]) {
        let current = destinations.firstIndex(of: currentDestination)
        let next = current.map { $0 + offset } ?? (offset < 0 ? destinations.count - 1 : 0)
        if destinations.indices.contains(next) {
            open(destinations[next])
        }
    }

    private func sidebarRow(_ destination: SettingsDestination) -> some View {
        let page = destination.page
        return Label {
            VStack(alignment: .leading, spacing: 1) {
                Text(destination.title)
                    .fontWeight(.regular)
                    .lineLimit(2)
                if destination.item != nil {
                    Text(page.title)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        } icon: {
            Image(systemName: page.symbol)
                .font(.system(size: 10, weight: .medium))
                .foregroundStyle(.white)
                .frame(width: 20, height: 20)
                .background(page.color.gradient, in: RoundedRectangle(cornerRadius: 5))
        }
        .padding(.vertical, 4)
        .accessibilityIdentifier(destination.accessibilityIdentifier)
    }

    @ViewBuilder
    private var detail: some View {
        switch selection {
            case .appearance:
                SettingsAppearancePage()
            case .shortcuts:
                SettingsShortcutsPage(store: shortcuts)
            case .fonts:
                SettingsFontsPage()
            case .diff:
                SettingsDiffPage()
            case .workflow:
                SettingsWorkflowPage()
            case .integrations:
                Form {
                    SettingsAgentSkillsSection()
                    SettingsToolSections(availability: toolAvailability)
                    SettingsCLISections(diagnostics: cliDiagnostics, forgeLogins: forgeLogins)
                }
                .formStyle(.grouped)
            case .jujutsu:
                Form {
                    JJConfigView(config: jjConfig)
                }
                .formStyle(.grouped)
            case .dataPrivacy:
                SettingsDataPrivacyPage(windowManager: windowManager)
            case .flock:
                FlockPage()
            case .about:
                ScrollView {
                    AboutView(embedded: true, updater: updater)
                }
        }
    }
}
