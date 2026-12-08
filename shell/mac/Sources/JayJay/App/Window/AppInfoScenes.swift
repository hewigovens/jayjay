import JayJayCore
import SwiftUI

struct AppInfoScenes: Scene {
    let settings: AppSettings
    let updater: SparkleUpdater
    let windowManager: RepoWindowManager
    let flock: FlockModel
    let notifications: NotificationManager

    var body: some Scene {
        Settings {
            SettingsView(updater: updater, windowManager: windowManager)
                .appEnvironment(settings)
                .environment(flock)
                .environment(notifications)
        }
        .defaultSize(width: 800, height: 560)
        .windowResizability(.contentMinSize)

        Window(Localized.Menu.aboutJayjay, id: AppWindows.about) {
            AboutView(updater: updater)
                .appEnvironment(settings)
                .environment(flock)
        }
        .handlesExternalEvents(matching: [])
        .windowResizability(.contentSize)
        .defaultSize(width: 420, height: 460)

        Window(Localized.Menu.keyboardShortcuts, id: AppWindows.shortcuts) {
            KeyboardShortcutsView()
                .appEnvironment(settings)
        }
        .handlesExternalEvents(matching: [])
        .windowStyle(.hiddenTitleBar)
        .windowResizability(.contentSize)
        .defaultSize(width: 720, height: 560)
    }
}
