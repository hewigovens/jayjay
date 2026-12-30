import Foundation
import JayJayCore

extension RepoWindowManager {
    /// With workspace tabs on a picked workspace opens in its own tab and `alternate` switches in place; with tabs off it is the other way round.
    func pickWorkspace(from viewModel: RepoViewModel, at path: String, alternate: Bool, changePath: (String) -> Void) {
        if alternate != settings.workspaceTabs {
            openRepo(path)
        } else {
            switchRepo(from: viewModel, to: path, changePath: changePath)
        }
    }

    func switchRepo(from viewModel: RepoViewModel, to path: String, changePath: (String) -> Void) {
        let target = normalizedRepositoryPath(path: path.standardizedRepositoryLocation)
        guard !isRemovingRepo(at: target), target != normalizedRepositoryPath(path: viewModel.repoPath) else { return }
        settings.recordOpenedRepo(target)
        if activateRepo(target) {
            return
        }
        // Keep the source model alive until the destination opens, so a failed switch can return to it.
        viewModel.switchTarget = target
        changePath(target)
    }

    /// Ends a switch that did not land; false, after retiring the source, when it was removed meanwhile or another window now shows it.
    func endSwitch(returningTo source: RepoViewModel, in windowNumber: Int?) -> Bool {
        source.switchTarget = nil
        let shownElsewhere = repoWindows(at: [normalizedRepositoryPath(path: source.repoPath)])
            .contains { $0.windowNumber != windowNumber }
        guard !source.isShuttingDown, !source.workspaceVanished, !shownElsewhere else {
            retire(source)
            return false
        }
        return true
    }
}
