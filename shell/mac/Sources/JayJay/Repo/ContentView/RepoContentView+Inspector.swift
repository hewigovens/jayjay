import JayJayCore
import SwiftUI

extension RepoContentView {
    enum InspectorTab: String, CaseIterable {
        case operations, evolution

        var title: String {
            switch self {
                case .operations: Localized.Repo.operationLog
                case .evolution: Localized.Repo.evolution
            }
        }

        var symbol: String {
            switch self {
                case .operations: "clock.arrow.circlepath"
                case .evolution: "arrow.triangle.branch"
            }
        }
    }

    private var inspectorTab: InspectorTab {
        viewModel.evolog == nil ? .operations : .evolution
    }

    var inspectorPanel: some View {
        VStack(spacing: 0) {
            if !toolbarRoom.seatsInspectorTabs {
                inspectorTabControl
                    .padding(.horizontal, 8)
                    .padding(.vertical, 6)
                Divider()
            }
            if let state = viewModel.evolog {
                if let evolution {
                    EvologView(
                        viewModel: evolution,
                        target: viewModel.change(for: state.rev),
                        isRestoring: viewModel.isRestoringEvologVersion,
                        onRestore: { viewModel.restoreEvologVersion($0) }
                    )
                    .background(KeyboardOwner())
                    .disabled(detailInteractionActive)
                } else {
                    LoadingStatus(label: Localized.Evolog.loadingEvolutionEllipsis)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            } else {
                operationLogPanel
            }
        }
        .background(settings.navigationBackground(colorScheme))
        .onChange(of: operationLog.isShown) { _, visible in
            if !visible { viewModel.dismissEvolog() }
        }
        .onChange(of: viewModel.evolog, initial: true) { previous, state in
            if let state, previous?.rev != state.rev || state.entries == nil { showsOperationLog = true }
            hideEvolutionSnapshots = state == nil ? true : evolution?.hideSnapshots ?? hideEvolutionSnapshots
            guard let state, let entries = state.entries else {
                evolution = nil
                return
            }
            if let evolution, evolution.changeId == state.rev {
                evolution.show(entries)
            } else {
                let model = EvologViewModel(entries: entries, changeId: state.rev, repo: viewModel.repo, diffStore: viewModel.diffStore)
                model.setHideSnapshots(hideEvolutionSnapshots)
                evolution = model
            }
        }
    }

    var inspectorTabControl: some View {
        ViewThatFits(in: .horizontal) {
            inspectorTabs(labels: true)
            inspectorTabs(labels: false)
        }
        .padding(2)
        .glassEffect(in: .capsule)
    }

    private func inspectorTabs(labels: Bool) -> some View {
        HStack(spacing: 0) {
            ForEach(InspectorTab.allCases, id: \.self) { tab in
                Button {
                    guard inspectorTab != tab else { return }
                    if tab == .operations {
                        viewModel.dismissEvolog()
                    } else if let rev = viewModel.selectedChangeId {
                        viewModel.showEvolog(rev: rev)
                    }
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: tab.symbol)
                            .jayjayFont(13)
                        if labels {
                            Text(tab.title)
                        } else if inspectorTab == tab {
                            ViewThatFits(in: .horizontal) {
                                Text(tab.title).fixedSize()
                                Color.clear.frame(width: 0, height: 0)
                            }
                        }
                    }
                    .jayjayFont(11, weight: .medium)
                    .lineLimit(1)
                    .fixedSize(horizontal: labels, vertical: true)
                    .padding(.horizontal, 8)
                    .frame(maxWidth: labels || inspectorTab == tab ? .infinity : 42, minHeight: 24)
                    .contentShape(Rectangle())
                    .background(Color.primary.opacity(inspectorTab == tab ? 0.11 : 0), in: Capsule())
                }
                .buttonStyle(.plain)
                .foregroundStyle(.primary)
                .help(tab == .operations && inspectorTab == .evolution ? Localized.Repo.closeEvolutionViewEsc : tab.title)
                .accessibilityLabel(tab.title)
                .accessibilityAddTraits(inspectorTab == tab ? .isSelected : [])
                .accessibilityIdentifier("inspector.\(tab.rawValue)")
                .disabled(tab == .evolution && (detailInteractionActive || !viewModel.showsSingleChange))
            }
        }
    }
}
