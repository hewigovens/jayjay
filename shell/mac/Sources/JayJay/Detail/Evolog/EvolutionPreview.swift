import JayJayCore
import SwiftUI

struct EvolutionPreview: View {
    let viewModel: EvologViewModel
    let filePath: String?

    var body: some View {
        VStack(spacing: 0) {
            if let from = viewModel.selectedFromCommitId,
               let to = viewModel.selectedToCommitId
            {
                comparisonHeader(from: from, to: to)
                Divider()
            }
            diffContent
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .onChange(of: filePath, initial: true) { previous, path in
            viewModel.followFileSelection(path, changed: previous != path)
        }
    }

    @ViewBuilder
    private var diffContent: some View {
        if let error = viewModel.interdiffError {
            DiffLoadErrorView(message: error) { viewModel.loadInterdiff() }
        } else if let detail = viewModel.interdiffDetail {
            if detail.diff.isEmpty {
                ContentUnavailableView(
                    Localized.Repo.noFileChanges,
                    systemImage: "equal.circle",
                    description: Text(Localized.Repo.descriptionOnlyOrIdenticalToThe)
                )
            } else {
                fileDiff
            }
        } else if viewModel.interdiffLoading {
            ProgressView().controlSize(.small)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func comparisonHeader(from: String, to: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(Localized.Repo.comparingVersions)
                    .jayjayFont(12, weight: .medium)
                    .accessibilityIdentifier(AID.Evolog.comparisonBanner)
                Spacer(minLength: 0)
                if let files = viewModel.interdiffDetail?.diff, files.count > 1 {
                    Menu(Localized.Repo.filesChangedCount(count: files.count)) {
                        ForEach(files, id: \.path) { hunk in
                            Button { viewModel.selectFile(hunk.path) } label: {
                                Label(hunk.path, systemImage: EvologDisplay.hunkIcon(hunk.hunkType))
                            }
                        }
                    }
                    .fixedSize()
                }
            }
            HStack(spacing: 6) {
                Button { viewModel.reverseComparison() } label: {
                    Image(systemName: "arrow.left.arrow.right").foregroundStyle(.orange)
                }
                .iconButtonStyle()
                .disabled(!viewModel.canReverseComparison)
                .help(Localized.Repo.reverseComparisonDirection)
                .accessibilityIdentifier(AID.Evolog.reverseComparison)
                versionLabel(from)
                Image(systemName: "arrow.right").jayjayFont(10).foregroundStyle(.secondary)
                versionLabel(to)
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .background(.orange.opacity(0.08))
    }

    private func versionLabel(_ commitId: String) -> some View {
        Text(String(commitId.prefix(12)))
            .jayjayFont(12, weight: .semibold, design: .monospaced)
            .lineLimit(1)
    }

    @ViewBuilder
    private var fileDiff: some View {
        if let error = viewModel.fileError {
            DiffLoadErrorView(message: error) { viewModel.loadFile(path: viewModel.selectedPath) }
        } else if let diff = viewModel.fileDiff {
            DiffSection(
                hunk: diff.hunk,
                rev: diff.to,
                repo: viewModel.repo,
                actions: nil,
                isWorkingCopy: false,
                diffStore: viewModel.diffStore,
                reviewStore: nil,
                noteEditor: .constant(nil),
                compareFromRev: diff.from
            )
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier(AID.Evolog.preview)
            .id("\(diff.from)|\(diff.to)|\(diff.hunk.path)")
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if viewModel.fileLoading {
            ProgressView().controlSize(.small)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            ContentUnavailableView(
                Localized.Repo.selectAFile,
                systemImage: "doc",
                description: Text(Localized.Repo.pickAFileFromTheList)
            )
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}
