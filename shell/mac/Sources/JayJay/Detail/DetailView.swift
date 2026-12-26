import JayJayCore
import SwiftUI

struct DetailView: View {
    let repoPath: String
    let repo: JayJayRepo?
    let detail: ChangeDetail?
    let actions: (any ChangeActions & DAGActions)?
    let onEditDescription: (String, String) -> Void
    let reviewStore: ReviewStore
    let diffStore: DiffStore
    var comparison: Comparison?
    var onClearCompare: (() -> Void)?
    var onReverseCompare: (() -> Void)?
    var onRevealChangeInDag: ((String) -> Void)?
    var onResolveDivergent: ((String) -> Void)?
    var divergentVersionCount = 0
    @Binding var activePane: ActivePane
    var evolution: EvologViewModel?
    var conflictedBookmarkNames: Set<String> = []
    var selectionWithoutDiffCount = 0
    var onInteractionStateChanged: (Bool) -> Void = { _ in }
    @State private var paneSize = CGSize.zero

    var body: some View {
        if selectionWithoutDiffCount > 1 {
            ContentUnavailableView(
                Localized.Repo.changesSelectedCount(count: selectionWithoutDiffCount),
                systemImage: "square.stack.3d.up.slash",
                description: Text(
                    Localized.Repo.theseChangesDontFormASingleLinear
                )
            )
            .accessibilityIdentifier(AID.Detail.selectionWithoutDiff)
        } else if let detail {
            ChangeDetailView(
                repoPath: repoPath, repo: repo, detail: detail,
                actions: actions, onEditDescription: onEditDescription,
                reviewStore: reviewStore, diffStore: diffStore,
                comparison: comparison,
                onClearCompare: onClearCompare,
                onReverseCompare: onReverseCompare,
                onRevealChangeInDag: onRevealChangeInDag,
                onResolveDivergent: onResolveDivergent,
                divergentVersionCount: divergentVersionCount,
                activePane: $activePane,
                conflictedBookmarkNames: conflictedBookmarkNames,
                evolution: evolution,
                onInteractionStateChanged: onInteractionStateChanged,
                paneSize: paneSize
            )
            .onGeometryChange(for: CGSize.self) { $0.size } action: { paneSize = $0 }
            .id("\(detail.info.selectionRevision)|\(comparison?.fromId ?? "")")
        } else {
            ContentUnavailableView(
                Localized.Repo.selectAChangeTitle, systemImage: "doc.text",
                description: Text(Localized.Repo.chooseAChangeFromTheList)
            )
        }
    }
}
