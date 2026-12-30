import JayJayCore
import SwiftUI

struct AppCommands: Commands {
    let settings: AppSettings
    let windowManager: RepoWindowManager
    @AppStorage(AppSettings.showsStatusBarKey) var showsStatusBar = true
    @AppStorage(AppSettings.showsOperationLogKey) var showsOperationLog = false

    var body: some Commands {
        CommandGroup(replacing: .windowArrangement) {}
        CommandGroup(replacing: .singleWindowList) {}

        CommandGroup(after: .sidebar) {
            Button(Localized.Repo.refresh) { ActiveRepoTracker.shared.handler?.performShortcut(.refresh) }
                .keyboardShortcut(AppShortcut.refresh)
                .disabled(ActiveRepoTracker.shared.handler == nil)

            Button { settings.sidebarHidden.toggle() } label: {
                Label(settings.sidebarHidden ? Localized.Menu.showSidebar : Localized.Menu.hideSidebar, systemImage: "sidebar.leading")
            }
            .keyboardShortcut(AppShortcut.toggleSidebar)
            .disabled(ActiveRepoTracker.shared.handler == nil)

            Button { showsStatusBar.toggle() } label: {
                Label(showsStatusBar ? Localized.Menu.hideStatusBar : Localized.Menu.showStatusBar, systemImage: "rectangle.bottomthird.inset.filled")
            }
            .keyboardShortcut(AppShortcut.toggleStatusBar)
            .disabled(ActiveRepoTracker.shared.handler == nil)

            Button { showsOperationLog.toggle() } label: {
                Label(showsOperationLog ? Localized.Menu.hideOperationLog : Localized.Menu.showOperationLog, systemImage: "clock.arrow.circlepath")
            }
            .keyboardShortcut(AppShortcut.operationLog)
            .disabled(ActiveRepoTracker.shared.handler == nil)

            Divider()

            Button { settings.zoomIn() } label: {
                Label(Localized.Menu.zoomIn, systemImage: "plus.magnifyingglass")
            }
            .keyboardShortcut(AppShortcut.zoomIn)

            Button { settings.zoomOut() } label: {
                Label(Localized.Menu.zoomOut, systemImage: "minus.magnifyingglass")
            }
            .keyboardShortcut(AppShortcut.zoomOut)

            Button { settings.resetZoom() } label: {
                Label(Localized.Menu.resetZoom, systemImage: "1.magnifyingglass")
            }
            .keyboardShortcut(AppShortcut.resetZoom)
        }

        CommandGroup(after: .pasteboard) {
            Button {
                if let window = NSApp.keyWindow,
                   let tv = window.activeDiffTextView
                {
                    window.makeFirstResponder(tv)
                    let item = NSMenuItem()
                    item.tag = Int(NSFindPanelAction.showFindPanel.rawValue)
                    tv.performFindPanelAction(item)
                }
            } label: {
                Label(Localized.Menu.findEllipsis, systemImage: "magnifyingglass")
            }
            .keyboardShortcut(AppShortcut.findInDiff)

            Button { ActiveRepoTracker.shared.handler?.goToDefinition() } label: {
                Label(Localized.Menu.goToDefinition, systemImage: "arrow.turn.down.right")
            }
            .disabled(ActiveRepoTracker.shared.handler?.canGoToDefinition != true)
        }

        CommandGroup(replacing: .newItem) {
            Button {
                windowManager.openRepositoryPicker()
            } label: {
                Label(Localized.Menu.openRepositoryEllipsis, systemImage: "folder")
            }
            .keyboardShortcut(AppShortcut.openRepository)

            Button {
                windowManager.openRemoteRepository()
            } label: {
                Label(Localized.Ssh.openRemoteRepositoryEllipsis, systemImage: "network")
            }

            Button {
                windowManager.showCloneRepository()
            } label: {
                Label(Localized.Menu.cloneRepositoryEllipsis, systemImage: "square.and.arrow.down")
            }

            Menu {
                if settings.recentRepos.isEmpty {
                    Text(Localized.Menu.noRecentRepositories)
                } else {
                    ForEach(settings.recentRepos, id: \.self) { path in
                        Button {
                            windowManager.openRepo(path)
                        } label: {
                            Label(
                                path.repositoryLocationTitle,
                                systemImage: "arrow.triangle.branch"
                            )
                        }
                    }

                    Divider()

                    Button {
                        settings.recentRepos = []
                        settings.lastOpenedRepo = nil
                    } label: {
                        Label(Localized.Common.clear, systemImage: "trash")
                    }
                }
            } label: {
                Label(Localized.Menu.openRecent, systemImage: "clock")
            }
        }
    }
}
