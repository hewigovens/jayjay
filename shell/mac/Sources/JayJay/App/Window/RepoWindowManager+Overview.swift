import AppKit
import JayJayCore

struct OverviewRegistration {
    weak var window: NSWindow?
    weak var viewModel: OverviewViewModel?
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

    func overviewWindowDidAppear(_ window: NSWindow, showing viewModel: OverviewViewModel) {
        overviewWindows[normalizedRepositoryPath(path: viewModel.repoPath)] = OverviewRegistration(window: window, viewModel: viewModel)
    }

    func closeOverviewWindows(at paths: Set<String>) {
        for path in paths {
            overviewWindows.removeValue(forKey: path)?.window?.close()
        }
    }

    func overview(at path: String) -> OverviewViewModel? {
        guard let registration = overviewWindows[normalizedRepositoryPath(path: path.standardizedRepositoryLocation)],
              let window = registration.window, liveWindows.contains(window)
        else { return nil }
        return registration.viewModel
    }

    /// The window's view model is created by its scene, so a caller that just opened the Overview polls for it.
    func loadedOverview(at path: String, timeout: Duration) async -> OverviewViewModel? {
        let deadline = ContinuousClock.now + timeout
        while ContinuousClock.now < deadline {
            if let overview = overview(at: path), overview.hasLoaded {
                return overview
            }
            try? await Task.sleep(for: .milliseconds(50))
        }
        return nil
    }
}
