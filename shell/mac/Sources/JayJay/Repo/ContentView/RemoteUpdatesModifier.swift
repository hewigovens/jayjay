import SwiftUI

struct RemoteUpdatesModifier: ViewModifier {
    let viewModel: RepoViewModel
    let checksRemoteUpdates: Bool
    let notificationsEnabled: Bool
    let appearsActive: Bool
    let notifications: NotificationManager

    private var storePath: String {
        viewModel.repo.repositoryStorePath()
    }

    private var shouldPollInBackground: Bool {
        checksRemoteUpdates && notificationsEnabled && notifications.authorizationStatus != .denied
    }

    func body(content: Content) -> some View {
        content
            .onChange(of: appearsActive && checksRemoteUpdates, initial: true) { _, checks in
                if checks {
                    viewModel.checkRemoteUpdates()
                }
            }
            .onChange(of: appearsActive) { _, active in
                if active {
                    notifications.clearDelivered(kind: .remoteUpdates, storePath: storePath)
                }
            }
            .onChange(of: checksRemoteUpdates) { _, checks in
                if !checks {
                    notifications.resetRemoteUpdates(storePath: storePath)
                }
            }
            .task(id: shouldPollInBackground) {
                guard shouldPollInBackground else { return }
                while !Task.isCancelled {
                    try? await Task.sleep(for: RepoViewModel.remoteUpdateCheckInterval)
                    guard !Task.isCancelled else { return }
                    viewModel.checkRemoteUpdates()
                }
            }
            .onChange(of: viewModel.remoteUpdates) { _, updates in
                guard checksRemoteUpdates else { return }
                let repoPath = viewModel.repoPath
                let storePath = storePath
                let repoName = repoPath.repositoryLocationURL.repositoryDisplayName
                Task {
                    await notifications.handleRemoteUpdates(
                        updates,
                        repoPath: repoPath,
                        storePath: storePath,
                        repoName: repoName
                    )
                }
            }
    }
}
