import AppKit
import JayJayCore
import SwiftUI

extension ChangeDetailView {
    var reviewableDiff: [DiffHunk] {
        visibleDiff.filter(\.isReviewable)
    }

    var fileColumn: some View {
        let noteAccent = appSettings.appThemes.colors(for: colorScheme).noteAccent
        return VStack(spacing: 0) {
            HStack(spacing: 6) {
                Button {
                    appSettings.treeFileList.toggle()
                } label: {
                    Image(systemName: appSettings.treeFileList ? "list.bullet.indent" : "list.bullet")
                        .foregroundStyle(appSettings.treeFileList ? Color.accentColor : .secondary)
                        .jayjayFont(14)
                }
                .iconButtonStyle()
                .keyboardFocusStop(.treeToggle) { appSettings.treeFileList.toggle() }
                .help(appSettings.treeFileList ? Localized.Repo.showingFilesAsATree : Localized.Repo.showingFilesAsAFlatList)
                .accessibilityIdentifier(AID.FileList.treeToggle)
                Button {
                    toggleFileFilter()
                } label: {
                    Image(systemName: "magnifyingglass")
                        .foregroundStyle(showFileFilter ? Color.accentColor : .secondary)
                        .jayjayFont(14)
                }
                .iconButtonStyle()
                .keyboardFocusStop(.filterToggle, action: toggleFileFilter)
                .help(Localized.Repo.filterFiles)
                .accessibilityIdentifier(AID.FileList.filterToggle)
                reviewModeToggle
                showAllFilesToggle
                if showsReviewControls, activeReviewNoteCount > 0 {
                    Button {
                        showNotedFilesOnly.toggle()
                    } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "text.bubble.fill")
                                .jayjayFont(14)
                            Text("\(activeReviewNoteCount)")
                                .jayjayFont(10, weight: .medium)
                        }
                        .foregroundStyle(noteAccent)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 2)
                        .background(
                            showNotedFilesOnly
                                ? AnyShapeStyle(noteAccent.opacity(0.16))
                                : AnyShapeStyle(Color.clear),
                            in: RoundedRectangle(cornerRadius: 4, style: .continuous)
                        )
                    }
                    .buttonStyle(.plain)
                    .help(
                        showNotedFilesOnly
                            ? Localized.Repo.showingOnlyFilesWithReviewNotes
                            : Localized.Repo.showOnlyFilesWithReviewNotes
                    )
                    .accessibilityIdentifier(AID.ReviewNote.activeCount(activeReviewNoteCount))
                }
                if showsReviewedCount {
                    Button {
                        splitRequest = SplitSheetRequest(
                            paths: reviewedPaths.flatMap { path in
                                detail.diff.first(where: { $0.path == path })?.changedPaths ?? [path]
                            }
                        )
                    } label: {
                        Image(systemName: "arrow.branch")
                            .foregroundStyle(.secondary)
                            .jayjayFont(14)
                    }
                    .iconButtonStyle()
                    .help(Localized.Repo.splitCheckedFiles(count: reviewedPaths.count))
                    .accessibilityIdentifier(AID.SplitSheet.openButton)
                }
                if showsReviewMarks, !reviewedPaths.isEmpty || appSettings.hideReviewedFiles {
                    Button {
                        appSettings.hideReviewedFiles.toggle()
                    } label: {
                        Image(systemName: appSettings.hideReviewedFiles ? "eye.slash.fill" : "eye.slash")
                            .foregroundStyle(appSettings.hideReviewedFiles ? Color.accentColor : .secondary)
                            .jayjayFont(14)
                    }
                    .iconButtonStyle()
                    .help(appSettings.hideReviewedFiles ? Localized.Repo.showingOnlyUnreviewedFiles : Localized.Settings.hideReviewed)
                }
                Spacer(minLength: 8)
                Text(fileCountLabel)
                    .jayjayFont(12)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .help(showsReviewProgress ? reviewCountHelp : "")
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 6)
            .frame(minHeight: PaneLayout.headerHeight)

            if showFileFilter {
                HStack(spacing: 4) {
                    FilterField(text: $fileFilter, onSubmit: focusFileList, onCancel: dismissFileFilter)
                    Button {
                        dismissFileFilter()
                    } label: {
                        Image(systemName: "xmark.circle.fill").foregroundStyle(.tertiary)
                    }
                    .iconButtonStyle()
                }
                .padding(.horizontal, 14)
                .padding(.bottom, 6)
            }

            Group {
                if showsReviewBar {
                    ReviewProgressBar(reviewed: reviewedPaths.count, total: reviewableDiff.count)
                } else {
                    Divider()
                }
            }
            .frame(height: ReviewProgressBar.height, alignment: .bottom)

            if filteredDiff.isEmpty {
                Spacer(minLength: 0)
            } else if appSettings.treeFileList {
                treeFileList
            } else {
                flatFileList
            }
        }
        .scrollContentBackground(.hidden)
        .background(appSettings.readingBackground(colorScheme))
        .keyboardFocusStop(.fileList, action: focusFileList)
        .background(
            KeyDownMonitor(
                isActive: { activePane == .fileColumn && keyboardFocus?.control == nil },
                swallowsUnhandledKeys: true,
                onKeyDown: { event in handleFileColumnKey(event) }
            )
            .frame(width: 0, height: 0)
            .allowsHitTesting(false)
        )
    }

    /// A file picked from the list shows alone with the setting still on, so the toggle reads off and the next press brings every file back.
    private var showAllFilesToggle: some View {
        let showsAll = appSettings.showAllFileDiffs && fileSelection.paths.isEmpty
        let toggle = {
            appSettings.showAllFileDiffs = !showsAll
            if !showsAll {
                fileSelection = FileSelection()
            }
        }
        return Button(action: toggle) {
            Image(systemName: "rectangle.grid.1x2")
                .foregroundStyle(showsAll ? Color.accentColor : .secondary)
                .jayjayFont(14)
        }
        .iconButtonStyle()
        .keyboardFocusStop(.showAllFiles, action: toggle)
        .help(Localized.Settings.showAllFileDiffs)
        .accessibilityLabel(Localized.Repo.showAllFiles)
        .accessibilityValue(showsAll ? "on" : "off")
        .accessibilityIdentifier(AID.Diff.showAllFiles)
    }

    private var flatFileList: some View {
        ScrollViewReader { proxy in
            List(filteredDiff, id: \.path) { hunk in
                fileRowView(hunk: hunk)
                    .listRowInsets(FileRow.listInsets)
            }
            .listStyle(.plain)
            .scrollIndicators(.never)
            // The list estimates rows it has not laid out at its minimum height, and scrolling to a row past them falls short by the difference.
            .environment(\.defaultMinListRowHeight, PaneLayout.fileRowHeight(scale: typography.interfaceScale))
            .revealing(fileSelection.primary, again: contextMenuRequest?.id, with: proxy)
            .id(detail.info.commitId.id)
        }
    }

    private var treeFileList: some View {
        TreeFileList(
            filteredDiff: filteredDiff,
            treeEntries: fileTreeCache.entries(for: filteredDiff.map(\.path)),
            commitId: detail.info.commitId.id,
            selectedPath: fileSelection.primary,
            revealTrigger: contextMenuRequest?.id,
            collapsedDirs: $collapsedDirs,
            fileRowView: fileRowView,
            folderMenu: folderContextMenu
        )
    }

    func fileRowView(hunk: DiffHunk) -> some View {
        let noteCount = activeNoteCountsByPath[hunk.path] ?? 0
        return FileRow(
            hunk: hunk,
            isSelected: fileSelection.paths.contains(hunk.path),
            isPaneActive: activePane == .fileColumn,
            showReview: showsReviewMarks && hunk.isReviewable,
            reviewRollup: fileRollups[hunk.path] ?? .unreviewed,
            agentMarked: agentMarkedPaths.contains(hunk.path),
            noteCount: noteCount,
            hasConflict: conflictedPaths.contains(hunk.path),
            onToggleReview: { toggleReview([hunk.path]) }
        )
        .contentShape(Rectangle())
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AID.FileList.row(hunk.path))
        .accessibilityAddTraits(fileSelection.paths.contains(hunk.path) ? .isSelected : [])
        .modifier(FileMoveDragModifier(
            isEnabled: !isCompareMode && !detail.info.isImmutable && !hunk.isSubmodulePlaceholder,
            fileName: hunk.path.split(separator: "/").last.map(String.init) ?? hunk.path,
            makePayload: { moveFilesPayload(for: hunk.path) },
            coordinator: moveCoordinator
        ))
        .onTapGesture {
            activePane = .fileColumn
            NSApp.keyWindow?.makeFirstResponder(nil)
            handleFileSelection(hunk.path)
        }
        .selectionContextMenu(for: hunk.path, request: $contextMenuRequest) {
            fileContextMenu(for: hunk.path)
        }
    }

    var reviewCountHelp: String {
        let agentMarked = agentMarkedPaths.filter { path in
            fileRollups[path].map { $0 != .unreviewed } ?? false
        }.count
        let reviewed = reviewedPaths.count
        let total = reviewableDiff.count
        return switch (reviewMode == .on, agentMarked > 0) {
            case (true, true): Localized.Diff.filesReviewedWithAgent(reviewed: reviewed, total: total, agent: agentMarked)
            case (true, false): Localized.Repo.filesReviewedProgress(reviewed: reviewed, total: total)
            case (false, true): Localized.Diff.filesMarkedWithAgent(marked: reviewed, total: total, agent: agentMarked)
            case (false, false): Localized.Diff.filesMarkedProgress(marked: reviewed, total: total)
        }
    }

    private var showsReviewedCount: Bool {
        showsReviewMarks && !reviewableDiff.isEmpty && !reviewedPaths.isEmpty
    }

    /// In review mode the count reads as progress from the start, not only after the first mark.
    private var showsReviewProgress: Bool {
        showsReviewMarks && !reviewableDiff.isEmpty && (!reviewedPaths.isEmpty || reviewMode == .on)
    }

    /// Working-copy marks pick files to split or commit, so only review mode shows them as review progress.
    private var showsReviewBar: Bool {
        showsReviewProgress && reviewMode == .on
    }

    private var fileCountLabel: String {
        var parts = if !fileFilter.isEmpty {
            [Localized.Repo.filesFiltered(shown: filteredDiff.count, total: visibleDiff.count)]
        } else if showsReviewBar {
            [Localized.Diff.reviewedOfTotal(reviewed: reviewedPaths.count, total: reviewableDiff.count)]
        } else if showsReviewProgress {
            [Localized.Diff.markedOfTotal(marked: reviewedPaths.count, total: reviewableDiff.count)]
        } else {
            [Localized.Repo.fileCount(count: filteredDiff.count)]
        }
        if hiddenGitLfsCount > 0 {
            parts.append(Localized.Repo.lfsHidden(count: hiddenGitLfsCount))
        }
        if hiddenSubmoduleCount > 0 {
            parts.append(Localized.Repo.submodulesHidden(count: hiddenSubmoduleCount))
        }
        return parts.joined(separator: ", ")
    }
}
