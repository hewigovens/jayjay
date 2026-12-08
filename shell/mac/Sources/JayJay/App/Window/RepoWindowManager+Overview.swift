import AppKit
import JayJayCore

struct WeakWindow {
    weak var window: NSWindow?
}

extension RepoWindowManager {
    func openOverview(for path: String) {
        let normalizedPath = normalizedRepositoryPath(path: path.standardizedRepositoryLocation)
        if let window = overviewWindows[normalizedPath]?.window, liveWindows.contains(window) {
            activate(window)
            return
        }
        openWindowAction?(AppWindows.overview, normalizedPath)
    }

    func overviewWindowDidAppear(_ window: NSWindow, for path: String) {
        overviewWindows[normalizedRepositoryPath(path: path)] = WeakWindow(window: window)
    }

    func closeOverviewWindows(at paths: Set<String>) {
        for path in paths {
            overviewWindows.removeValue(forKey: path)?.window?.close()
        }
    }
}
