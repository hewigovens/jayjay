import AppKit
import JayJayCore
import SwiftUI

extension MergeEditorView {
    var resultPane: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(Localized.Repo.result)
                    .jayjayFont(12, weight: .semibold)
                if hasHunkView {
                    resultModePicker
                    if session.resultMode == .hunks {
                        Toggle(Localized.Merge.unresolvedOnly, isOn: $unresolvedOnly)
                            .toggleStyle(.checkbox)
                            .controlSize(.small)
                            .disabled(unresolvedHunks.isEmpty)
                            .accessibilityIdentifier(AID.Conflict.unresolvedOnly)
                    }
                    if let prompt = session.agentPrompt {
                        CopyIconButton(value: prompt, help: Localized.Merge.copyPrompt, label: Localized.Merge.copyPrompt)
                    }
                }
                Spacer()
                Text(resultHint)
                    .lineLimit(1)
                    .help(resultHint)
                    .jayjayFont(11)
                    .foregroundStyle(.secondary)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            Divider()
            if session.resultMode == .hunks, hasHunkView {
                MergeHunkList(
                    highlights: visibleHunks,
                    result: session.result,
                    picks: session.picks,
                    canRevisePicks: !session.editedByHand,
                    selectedHunk: $selectedHunk,
                    scroll: scroll,
                    sideName: session.sideName,
                    onUseSource: useHunkSource
                )
            } else {
                HighlightedRawResultView(
                    path: session.path,
                    text: $session.result,
                    isEditable: session.isText,
                    accessibilityIdentifier: AID.Conflict.editorResult,
                    onTextChanged: session.resultChanged,
                    preparedText: session.highlights?.resultText,
                    preparedHighlightedLines: session.highlights?.result,
                    scroll: scroll
                )
            }
        }
    }

    private var resultModePicker: some View {
        Picker(Localized.Merge.resultView, selection: $session.resultMode) {
            Label(Localized.Repo.hunks, systemImage: "square.split.2x1")
                .tag(MergeResultMode.hunks)
                .accessibilityIdentifier(AID.Conflict.editorHunks)
            Label(Localized.Repo.raw, systemImage: "chevron.left.forwardslash.chevron.right")
                .tag(MergeResultMode.raw)
                .accessibilityIdentifier(AID.Conflict.editorRaw)
        }
        .pickerStyle(.segmented)
        .tint(Color(nsColor: .unemphasizedSelectedContentBackgroundColor))
        .labelsHidden()
        .controlSize(.small)
        .fixedSize()
    }

    private var resultHint: String {
        if let selectedSource = session.selectedSource {
            return Localized.Merge.usingSource(source: session.sideName(selectedSource))
        }
        if session.isText {
            return Localized.Merge.editFreelyRemainingMarkersAreSaved
        }
        return Localized.Merge.nonTextConflictsCanBeResolved
    }

    private var hasHunkView: Bool {
        !(session.highlights?.hunks.isEmpty ?? true)
    }

    private var unresolvedHunks: [MergeHunkHighlights] {
        (session.highlights?.hunks ?? []).filter { session.picks[$0.id] == nil && mergeHunkIsUnresolved(result: session.result, hunk: $0.hunk) }
    }

    func updateScrollPresentation() {
        scroll.isRaw = session.resultMode == .raw || !hasHunkView
        if session.resultMode == .hunks {
            ensureHunkSelection()
        }
        scroll.reveal(hunk: selectedHunk)
    }

    private var visibleHunks: [MergeHunkHighlights] {
        let unresolved = unresolvedHunks
        return unresolvedOnly && !unresolved.isEmpty ? unresolved : session.highlights?.hunks ?? []
    }

    func ensureHunkSelection() {
        let unresolved = unresolvedHunks
        if unresolved.isEmpty { unresolvedOnly = false }
        let visible = unresolvedOnly ? unresolved : session.highlights?.hunks ?? []
        if !visible.contains(where: { $0.id == selectedHunk }) {
            selectedHunk = unresolved.first?.id
        }
    }

    func useSelectedHunk(_ source: MergeHunkChoice) {
        ensureHunkSelection()
        guard let selectedHunk,
              let hunk = session.highlights?.hunks.first(where: { $0.id == selectedHunk })?.hunk
        else { return }
        useHunkSource(hunk, source)
    }

    func useHunkSource(_ hunk: MergeEditorHunk, _ source: MergeHunkChoice) {
        guard session.useHunkSource(hunk, source, undoManager: undoManager) else { return }
        if source == .reset {
            selectedHunk = hunk.index
            return
        }
        let remaining = unresolvedHunks
        selectedHunk = remaining.first(where: { $0.id > hunk.index })?.id
            ?? remaining.first(where: { $0.id != hunk.index })?.id
    }

    func handleMergeKey(_ event: NSEvent) -> Bool {
        let hunkKeys: [AppShortcut] = [.acceptLeftHunk, .acceptRightHunk, .previousHunk, .nextHunk]
        switch hunkKeys.first(where: { $0.matches(event) }) {
            case .acceptLeftHunk: useSelectedHunk(.left)
            case .acceptRightHunk: useSelectedHunk(.right)
            case .previousHunk: moveHunkSelection(-1)
            case .nextHunk: moveHunkSelection(1)
            default: return false
        }
        return true
    }

    func moveHunkSelection(_ delta: Int) {
        let hunks = unresolvedHunks
        guard let current = selectedHunk else {
            selectedHunk = delta > 0 ? hunks.first?.id : hunks.last?.id
            return
        }
        if delta > 0 {
            selectedHunk = hunks.first(where: { $0.id > current })?.id ?? hunks.first?.id
        } else {
            selectedHunk = hunks.last(where: { $0.id < current })?.id ?? hunks.last?.id
        }
    }
}

private struct HighlightedRawResultView: View {
    let path: String
    @Binding var text: String
    let isEditable: Bool
    let accessibilityIdentifier: String
    let onTextChanged: () -> Void
    let scroll: MergeScrollCoordinator
    @State private var highlightedText: String?
    @State private var highlightedLines: [[DiffSpan]]?
    @State private var isReady: Bool

    init(
        path: String,
        text: Binding<String>,
        isEditable: Bool,
        accessibilityIdentifier: String,
        onTextChanged: @escaping () -> Void,
        preparedText: String?,
        preparedHighlightedLines: [[DiffSpan]]?,
        scroll: MergeScrollCoordinator
    ) {
        self.path = path
        _text = text
        self.isEditable = isEditable
        self.accessibilityIdentifier = accessibilityIdentifier
        self.onTextChanged = onTextChanged
        self.scroll = scroll
        let ready = preparedText == text.wrappedValue && preparedHighlightedLines != nil
        _highlightedText = State(initialValue: ready ? preparedText : nil)
        _highlightedLines = State(initialValue: ready ? preparedHighlightedLines : nil)
        _isReady = State(initialValue: ready)
    }

    var body: some View {
        if isReady {
            CodeTextView(
                path: path,
                text: $text,
                isEditable: isEditable,
                wrapsLines: true,
                presentation: .editorPane,
                accessibilityIdentifier: accessibilityIdentifier,
                onTextChanged: onTextChanged,
                preparedText: highlightedText,
                preparedHighlightedLines: highlightedLines,
                mergeScroll: scroll,
                mergePane: .result
            )
        } else {
            LoadingHUD(accessibilityIdentifier: AID.Conflict.editorPreparing)
                .task(id: text) {
                    let requestedText = text
                    let path = path
                    let lines = await Task.detached(priority: .userInitiated) {
                        highlightFileLines(path: path, content: requestedText)
                    }.value
                    guard !Task.isCancelled, text == requestedText else { return }
                    highlightedText = requestedText
                    highlightedLines = lines
                    isReady = true
                }
        }
    }
}
