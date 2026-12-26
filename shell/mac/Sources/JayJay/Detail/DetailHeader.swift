import JayJayCore
import SwiftUI

extension ChangeDetailView {
    static func canEnterConflictEditor(info: ChangeInfo, hunk: DiffHunk, isCompareMode: Bool) -> Bool {
        !info.isImmutable && !isCompareMode && hunk.supportsConflictEditor
    }

    var byline: some View {
        ViewThatFits(in: .horizontal) {
            byline(showsDate: true, showsCommit: true)
            byline(showsDate: false, showsCommit: true)
            byline(showsDate: false, showsCommit: false)
        }
    }

    private func byline(showsDate: Bool, showsCommit: Bool) -> some View {
        HStack(spacing: 6) {
            bylineAuthors
            bylineSeparator
            changeIdentifier(\.compact)
            if showsCommit {
                commitIdentifier(\.compact)
            }
            if showsDate {
                bylineSeparator
                Text(changeDate)
                    .jayjayFont(11)
                    .foregroundStyle(.secondary)
            }
            Spacer(minLength: 8)
            diffActions
            if let visibleDiffStats {
                diffStatsView(visibleDiffStats)
            }
            ForEach(detail.info.bookmarks, id: \.self) { bookmarkChip($0) }
            ForEach(detail.info.tags, id: \.self) { tagChip($0) }
        }
        .lineLimit(1)
    }

    @ViewBuilder func changeIdentifier(_ text: KeyPath<ShortId, String>) -> some View {
        IdentifierText(
            value: detail.info.changeId[keyPath: text],
            prefixLength: Int(detail.info.changeId.shortLen),
            prefixStyle: .changeId
        )
        CopyIconButton(value: detail.info.changeId.id, help: Localized.Repo.copyChange)
    }

    @ViewBuilder func commitIdentifier(_ text: KeyPath<ShortId, String>) -> some View {
        IdentifierText(
            value: detail.info.commitId[keyPath: text],
            prefixLength: Int(detail.info.commitId.shortLen),
            prefixStyle: .commitId
        )
        .help(Localized.Repo.commitNamed(id: detail.info.commitId.id))
        .accessibilityIdentifier(AID.Detail.commitId)
        .accessibilityValue(detail.info.commitId.id)
        CopyIconButton(value: detail.info.commitId.id, help: Localized.Repo.copyCommit)
    }

    func avatar(for person: CommitAuthor) -> some View {
        let commit = person == detail.info.author ? detail.info.commitId.id : nil
        return CommitAvatar(author: person, repo: repo, commit: commit, size: 14)
    }

    private var bylineAuthors: some View {
        let people = [detail.info.author] + detail.info.coAuthors
        return HStack(spacing: 5) {
            HStack(spacing: -4) {
                ForEach(Array(people.prefix(3).enumerated()), id: \.offset) { index, person in
                    avatar(for: person)
                        .background(Circle().fill(.background).padding(-1.5))
                        .zIndex(Double(-index))
                }
            }
            Text(changeCreditLine(change: detail.info))
                .jayjayFont(11)
        }
        .textSelection(.enabled)
        .help(people.map(\.identity).joined(separator: "\n"))
    }

    var visibleDiffStats: DiffStats? {
        guard let stats = diffStats?.value, stats.insertions > 0 || stats.deletions > 0 else { return nil }
        return stats
    }

    func diffStatsView(_ stats: DiffStats) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 4) {
            if stats.insertions > 0 {
                diffStat("+\(stats.insertions)", color: .green)
            }
            if stats.deletions > 0 {
                diffStat("-\(stats.deletions)", color: .red)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityIdentifier(AID.Detail.diffStats(insertions: stats.insertions, deletions: stats.deletions))
    }

    private func diffStat(_ value: String, color: Color) -> some View {
        Text(value)
            .jayjayFont(11, weight: .semibold, design: .monospaced)
            .foregroundStyle(color)
    }

    private var bylineSeparator: some View {
        Text("·")
            .jayjayFont(11)
            .foregroundStyle(.tertiary)
            .accessibilityHidden(true)
    }

    var compareBanner: some View {
        HStack(spacing: 8) {
            if comparison?.display?.isCombinedSelection == true {
                Image(systemName: "square.stack.3d.up.fill")
                    .foregroundStyle(.orange)
                    .accessibilityLabel(Localized.Repo.combinedSelection)
                    .accessibilityIdentifier(AID.Compare.combinedSelection)
            } else {
                Button {
                    onReverseCompare?()
                } label: {
                    Image(systemName: "arrow.left.arrow.right")
                        .foregroundStyle(.orange)
                }
                .iconButtonStyle()
                .disabled(onReverseCompare == nil)
                .help(Localized.Repo.reverseCompareDirection)
                .accessibilityIdentifier(AID.Compare.reverseDirection)
            }
            Text(comparison?.display?.title ?? Localized.Repo.comparing)
                .jayjayFont(12, weight: .medium)
                .accessibilityIdentifier(AID.Compare.banner)
            compareLabel(comparison?.display?.from ?? String(comparison?.fromId.prefix(8) ?? ""))
            Image(systemName: "arrow.right")
                .jayjayFont(10)
                .foregroundStyle(.secondary)
            compareLabel(comparison?.display?.to ?? String(detailRevision.prefix(8)))
            Spacer()
            diffActions
            Text(Localized.Repo.filesChangedCount(count: detail.diff.count))
                .jayjayFont(11)
                .foregroundStyle(.secondary)
            Button {
                onClearCompare?()
            } label: {
                Image(systemName: "xmark.circle.fill")
                    .foregroundStyle(.secondary)
            }
            .iconButtonStyle()
            .help(Localized.Repo.exitCompareMode)
        }
        .padding(.horizontal, PaneLayout.detailInset)
        .padding(.vertical, 8)
        .background(.orange.opacity(0.08), ignoresSafeAreaEdges: [])
    }

    private func tagChip(_ name: String) -> some View {
        HStack(spacing: 3) {
            Image(systemName: "tag")
                .jayjayFont(9, weight: .semibold)
                .foregroundStyle(.blue)
            Text(name).jayjayFont(11, design: .monospaced)
        }
        .padding(.horizontal, 6).padding(.vertical, 2)
        .background(Color.primary.opacity(0.08), in: .capsule)
        .lineLimit(1)
        .help(Localized.Repo.tagNamed(name: name))
    }

    private func bookmarkChip(_ name: String) -> some View {
        let conflicted = conflictedBookmarkNames.contains(name)
        return HStack(spacing: 3) {
            if conflicted {
                Image(systemName: "exclamationmark.triangle.fill")
                    .jayjayFont(9, weight: .semibold)
                    .foregroundStyle(.orange)
            }
            Text(name).jayjayFont(11, design: .monospaced)
        }
        .padding(.horizontal, 6).padding(.vertical, 2)
        .background(
            conflicted ? Color.orange.opacity(0.18) : appThemes.colors(for: colorScheme).bookmark.opacity(colorScheme == .dark ? 0.16 : 0.14),
            in: .capsule
        )
        .lineLimit(1)
        .help(
            conflicted
                ? Localized.Repo.conflictedBookmarkNamed(name: name)
                : Localized.Repo.bookmarkNamed(name: name)
        )
    }

    private func compareLabel(_ text: String) -> some View {
        Text(text)
            .jayjayFont(12, weight: .semibold, design: .monospaced)
            .lineLimit(1)
            .truncationMode(.middle)
    }

    var changeDate: String {
        if detail.info.isRoot { return Localized.Repo.rootChange }
        let millis = detail.info.author.timestampMillis
        return Date(timeIntervalSince1970: Double(millis) / 1000.0).formatted(.dateTime.year().month().day().hour().minute().locale(Localized.locale))
    }

    func divergentBar(onResolve: @escaping (String) -> Void) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "arrow.triangle.branch")
                .foregroundStyle(.orange)
            Text(Localized.Converge.detailVersions(count: max(divergentVersionCount, 2)))
                .jayjayFont(12, weight: .semibold)
            Spacer()
            Button(Localized.Converge.resolve) { onResolve(detail.info.changeId.id) }
                .buttonStyle(.bordered)
                .accessibilityIdentifier(AID.Converge.detailResolve)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(.orange.opacity(0.08))
    }

    func conflictBar(hunk: DiffHunk) -> some View {
        let path = hunk.path
        return HStack(spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.red)
            Text(Localized.Repo.conflict)
                .jayjayFont(12, weight: .semibold)
            Spacer()
            Button(Localized.Repo.useOurs) {
                actions?.resolveUseOurs(rev: detailRevision, path: path)
            }
            .buttonStyle(.bordered)
            .accessibilityIdentifier(AID.Conflict.useOurs(path))
            Button(Localized.Repo.useTheirs) {
                actions?.resolveUseTheirs(rev: detailRevision, path: path)
            }
            .buttonStyle(.bordered)
            .accessibilityIdentifier(AID.Conflict.useTheirs(path))
            resolutionButton(path: path, options: ConflictResolution.options(
                mergeEditor: repo.flatMap { $0.isRemote() ? nil : $0.mergeEditorName() },
                supportsConflictEditor: Self.canEnterConflictEditor(info: detail.info, hunk: hunk, isCompareMode: isCompareMode),
                editor: appSettings.externalEditor
            ))
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(.red.opacity(0.08))
    }

    @ViewBuilder private func resolutionButton(path: String, options: [ConflictResolution]) -> some View {
        if let primary = options.first {
            let others = options.dropFirst()
            Group {
                if others.isEmpty {
                    Button(primary.title(editor: appSettings.externalEditor)) { resolve(primary, path: path) }
                } else {
                    Menu {
                        ForEach(Array(others), id: \.self) { option in
                            Button(option.title(editor: appSettings.externalEditor)) { resolve(option, path: path) }
                                .disabled(isPreparing(option))
                        }
                    } label: {
                        Text(primary.title(editor: appSettings.externalEditor))
                    } primaryAction: {
                        resolve(primary, path: path)
                    }
                    .menuStyle(.button)
                    .fixedSize()
                }
            }
            .buttonStyle(.bordered)
            .disabled(isPreparing(primary))
            .accessibilityIdentifier(primary.accessibilityIdentifier(path: path))
        }
    }

    private func isPreparing(_ resolution: ConflictResolution) -> Bool {
        resolution == .inJayJay && conflictEditor?.isPreparing == true
    }

    private func resolve(_ resolution: ConflictResolution, path: String) {
        switch resolution {
            case .mergeEditor:
                actions?.resolveWithMergeEditor(rev: detailRevision, path: path)
            case .inJayJay:
                prepareConflictEditor(path: path)
            case let .editorTool(tool):
                actions?.resolveInEditor(rev: detailRevision, path: path, tool: tool)
            case .openInEditor:
                appSettings.openInEditor(filePath: path, repoPath: repoPath)
        }
    }
}

extension CommitAuthor {
    var identity: String {
        "\(name) <\(email)>"
    }
}
