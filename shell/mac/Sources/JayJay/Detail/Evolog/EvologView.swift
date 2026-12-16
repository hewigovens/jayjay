import AppKit
import JayJayCore
import SwiftUI

struct EvologView: View {
    let viewModel: EvologViewModel
    @Environment(\.colorScheme) private var colorScheme
    let target: ChangeInfo?
    let isRestoring: Bool
    let onRestore: (String) -> Void

    var body: some View {
        VStack(spacing: 0) {
            snapshotToggle
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(8)
            Divider()
            if viewModel.entries.isEmpty {
                ContentUnavailableView(
                    Localized.Repo.noEvolution,
                    systemImage: "clock.arrow.circlepath",
                    description: Text(Localized.Repo.thisChangeHasNoRecordedRewrites)
                )
            } else {
                entryList
                    .accessibilityElement(children: .contain)
                    .accessibilityIdentifier(AID.Evolog.entryList)
                    .accessibilityLabel(Localized.Repo.selectAVersion)
                    .accessibilityHint(Localized.Evolog.versionCount(count: viewModel.entries.count))
            }
        }
    }

    private var snapshotToggle: some View {
        Toggle(Localized.Repo.hideSnapshots, isOn: Binding(
            get: { viewModel.hideSnapshots },
            set: { viewModel.setHideSnapshots($0) }
        ))
        .toggleStyle(.checkbox)
        .jayjayFont(11)
        .help(Localized.Repo.hideConsecutiveWorkingCopySnapshots)
        .accessibilityIdentifier(AID.Evolog.hideSnapshots)
    }

    private var entryList: some View {
        List {
            ForEach(viewModel.displayedRows, id: \.self) { row in
                let entry = viewModel.entries[row.actionIndex]
                Group {
                    if row.isCollapsedRun {
                        InspectorHistoryRow(
                            symbol: "camera",
                            title: Localized.Evolog.snapshotCount(count: Int(row.count)),
                            timestampMillis: entry.timestampMillis,
                            identifier: nil
                        )
                    } else {
                        InspectorHistoryRow(
                            symbol: OperationIcon.symbol(for: entry.operation),
                            title: EvologDisplay.operationLabel(entry.operation),
                            timestampMillis: entry.timestampMillis,
                            identifier: entry.commitId,
                            detail: EvologDisplay.descriptionLabel(entry.description)
                        )
                    }
                }
                .contextMenu { versionMenu(commitId: entry.commitId.id) }
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier(
                    row.isCollapsedRun
                        ? AID.Evolog.snapshotRun(start: row.actionIndex, count: Int(row.count))
                        : AID.Evolog.version(row.actionIndex)
                )
                .listRowBackground(
                    viewModel.isSelected(row)
                        ? Color.accentColor.opacity(colorScheme == .dark ? 0.18 : 0.10)
                        : Color.clear
                )
                .accessibilityAddTraits(
                    viewModel.isSelected(row) ? .isSelected : []
                )
                .onTapGesture {
                    viewModel.select(
                        row,
                        click: SelectionClick(modifiers: NSEvent.modifierFlags)
                    )
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
    }

    @ViewBuilder
    private func versionMenu(commitId: String) -> some View {
        Button {
            onRestore(commitId)
        } label: {
            Label(Localized.Repo.restoreThisVersion, systemImage: "arrow.uturn.backward")
        }
        .disabled(isRestoring || target?.isImmutable == true)
        .help(restoreHelp)
        Button {
            viewModel.copyToPasteboard(commitId)
        } label: {
            Label(Localized.Menu.copyCommitId, systemImage: "doc.on.doc")
        }
        Button {
            viewModel.copyRestoreCommand(commitId, into: restoreIntoRev)
        } label: {
            Label(Localized.Repo.copyJjRestoreCommand, systemImage: "terminal")
        }
    }

    private var restoreIntoRev: String {
        if target?.isWorkingCopy == true {
            return "@"
        }
        return target?.selectionRevision ?? viewModel.changeId
    }

    private var restoreHelp: String {
        if target?.isImmutable == true {
            return Localized.Repo.immutableChangesCannotBeRestored
        }
        return Localized.Repo.restoreVersionInto(rev: restoreIntoRev)
    }
}
