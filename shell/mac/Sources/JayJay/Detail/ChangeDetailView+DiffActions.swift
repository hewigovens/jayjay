import JayJayCore
import SwiftUI

extension ChangeDetailView {
    func diffActions(showsTitles: Bool = true) -> some View {
        let sideBySide = appSettings.sideBySideDiff
        let toggleLayout = { appSettings.sideBySideDiff.toggle() }
        let openDiffEdit = { paneMode = .diffEdit }
        return HStack(spacing: 2) {
            if isStacked {
                FileCollapseButtons(
                    bindsShortcuts: false,
                    showsTitles: showsTitles,
                    onExpandAll: { collapsedFiles = [] },
                    onCollapseAll: { collapsedFiles = Set(shownHunks.map(\.path)) }
                )
            }
            Button(action: toggleLayout) {
                HeaderActionLabel(
                    title: sideBySide ? Localized.Diff.sideBySide : Localized.Diff.unified,
                    systemImage: sideBySide ? "rectangle.split.2x1" : "text.justify",
                    showsTitle: showsTitles
                )
            }
            .keyboardFocusStop(.diffLayout, action: toggleLayout)
            .help(sideBySide ? Localized.Diff.switchToUnified : Localized.Diff.switchToSideBySide)
            .accessibilityIdentifier(AID.Diff.layoutToggle)
            if canEnterDiffEdit, let hunk = selectedHunk, hunk.projection == nil {
                Button(action: openDiffEdit) {
                    HeaderActionLabel(title: Localized.Diff.editDiff, systemImage: "square.and.pencil", showsTitle: showsTitles)
                }
                .keyboardFocusStop(.editDiff, action: openDiffEdit)
                .help(Localized.Diff.openDedicatedDiffEditMode)
                .accessibilityIdentifier(AID.DiffEdit.open)
            }
        }
        .buttonStyle(HeaderActionButtonStyle())
        .minimumHitTarget()
        .fixedSize()
    }
}
