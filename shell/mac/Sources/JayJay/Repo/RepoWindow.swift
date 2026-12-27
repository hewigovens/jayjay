import JayJayCore
import SwiftUI

struct RepoWindow: View {
    private static var removingWorkspace: String {
        Localized.Repo.removingWorkspace
    }

    let repoPath: String
    let windowNumber: Int?
    let onSwitchWorkspace: (String) -> Void
    @State private var viewModel: RepoViewModel?
    @State private var initError: String?
    @State private var repoMissing = false
    @Environment(RepoWindowManager.self) private var windowManager

    var body: some View {
        Group {
            if let model = viewModel {
                let isSwitching = model.repoPath != repoPath
                // Keep the old content visible during a switch, then reset only repository-scoped view state at handoff.
                RepoContentView(viewModel: model, isSwitchingWorkspace: isSwitching, onSwitchWorkspace: { path in
                    if let windowNumber {
                        windowManager.workspaceDrafts.preserve(from: model, in: windowNumber)
                    }
                    onSwitchWorkspace(path)
                })
                .id(model.repoPath)
                .task(id: model.repoPath) {
                    guard model.repo.isRemote() else { return }
                    while !Task.isCancelled {
                        try? await Task.sleep(for: .seconds(3))
                        guard !Task.isCancelled else { return }
                        await model.pollSSH()
                    }
                }
                .disabled(isSwitching)
                .allowsHitTesting(!isSwitching)
            } else if let err = initError {
                RepoInitErrorView(repoPath: repoPath, error: err, repoMissing: repoMissing, onInitialize: initJJRepo)
            } else {
                ProgressView(Localized.Repo.loadingRepositoryEllipsis)
            }
        }
        .task(id: repoPath) { await openRepo() }
        .navigationTitle(viewModel?.windowTitle ?? repoPath.repositoryLocationURL.repositoryDisplayName)
        .toolbar(removing: .title)
        .background(WindowConfigurator { $0.representedURL = repoPath.repositoryLocationURL })
        .onChange(of: viewModel?.workspaceName) { labelTab() }
        .onChange(of: windowNumber) { labelTab() }
    }

    private func labelTab() {
        guard let windowNumber, let workspaceName = viewModel?.workspaceName else { return }
        NSApp.window(withWindowNumber: windowNumber)?.tab.title = workspaceName
    }

    private func openRepo() async {
        let path = repoPath
        guard viewModel?.repoPath != path else { return }
        // Off the main thread so the app stays responsive while loading large checkouts.
        let result = await Task.detached {
            Result {
                let repo = try JayJayRepo.open(path: path)
                return (
                    repo: repo,
                    primaryRoot: repo.primaryRoot(),
                    alias: try repo.repositoryAlias(),
                    workingCopyIsLarge: repo.workingCopyIsLarge(),
                    defaultRevsetPreset: repo.defaultRevsetPreset()
                )
            }
        }.value
        guard !Task.isCancelled else { return }
        switch result {
            case let .success(opened):
                let model = RepoViewModel(
                    path: path,
                    repo: opened.repo,
                    primaryRoot: opened.primaryRoot,
                    repositoryAlias: opened.alias,
                    workingCopyIsLarge: opened.workingCopyIsLarge,
                    defaultRevsetPreset: opened.defaultRevsetPreset
                )
                if let windowNumber, let draft = windowManager.workspaceDrafts.draft(for: path, in: windowNumber) {
                    model.commitSummaryDraft = draft.summary
                    model.commitDescriptionDraft = draft.body
                }
                guard windowManager.register(model) else {
                    leaveSwitch(error: Self.removingWorkspace, closingWindow: true)
                    return
                }
                await show(model)
            case let .failure(error):
                if case .RepoNotFound? = error as? JayError {
                    repoMissing = true
                } else {
                    repoMissing = false
                }
                leaveSwitch(error: error.friendlyDescription, closingWindow: false)
        }
    }

    /// The source stays on screen until the destination's first refresh lands, so a switch paints once.
    private func show(_ model: RepoViewModel) async {
        if let reveal = windowManager.takePendingReveal(for: model.repoPath) {
            model.revealAncestors(of: reveal.headChangeId, selecting: reveal.rev)
        } else {
            // Huge checkouts skip the snapshot on open (it's the slow part); small repos refresh eagerly.
            model.refresh(selecting: "@", snapshotWorkingCopy: !model.workingCopyIsLarge)
        }
        if let previous = viewModel {
            await model.waitForFirstLoad()
            guard !Task.isCancelled else {
                windowManager.retire(model)
                return
            }
            let abandoned: String? = if model.isShuttingDown {
                Self.removingWorkspace
            } else if model.workspaceVanished {
                Localized.Repo.theWorkspaceNoLongerExists
            } else {
                nil
            }
            if let abandoned {
                windowManager.retire(model)
                leaveSwitch(error: abandoned, closingWindow: true)
                return
            }
            windowManager.retire(previous)
        }
        initError = nil
        viewModel = model
    }

    /// Returns to the source while it can still be shown; otherwise fails the way a window without a source would.
    private func leaveSwitch(error: String, closingWindow: Bool) {
        if let previous = viewModel {
            if windowManager.endSwitch(returningTo: previous, in: windowNumber) {
                previous.error = error
                onSwitchWorkspace(previous.repoPath)
                return
            }
            viewModel = nil
        }
        if closingWindow {
            windowManager.closeRepoWindow(at: repoPath)
        } else {
            initError = error
        }
    }

    private func initJJRepo() {
        initError = nil
        let path = repoPath
        Task {
            let result = await Task.detached {
                Result {
                    try initJjGitRepo(path: path)
                }
            }.value
            switch result {
                case .success:
                    await openRepo()
                case let .failure(error):
                    initError = error.friendlyDescription
            }
        }
    }
}

private struct RepoInitErrorView: View {
    let repoPath: String
    let error: String
    let repoMissing: Bool
    let onInitialize: () -> Void

    var body: some View {
        VStack(spacing: 16) {
            Image(systemName: "exclamationmark.triangle")
                .font(.system(size: 40))
                .foregroundStyle(.orange)
            Text(Localized.Repo.failedToOpenRepository)
                .jayjayFont(16, weight: .semibold)
            Text(error)
                .jayjayFont(12)
                .foregroundStyle(.secondary)
                .textSelection(.enabled)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 360)
            if canInitialize {
                Button(Localized.Repo.initializeWithJjGitInit, action: onInitialize)
                    .buttonStyle(.borderedProminent)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var canInitialize: Bool {
        if repoPath.isSSHLocation {
            return repoMissing
        }
        var isDirectory: ObjCBool = false
        return FileManager.default.fileExists(atPath: repoPath, isDirectory: &isDirectory) && isDirectory.boolValue
            && enclosingWorkspaceRoot(path: repoPath) == nil
    }
}
