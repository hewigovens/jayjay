import SwiftUI

/// Reveal a fixed-width control with the pane so its labels never reflow mid-slide.
struct OperationLogToolbarSlot<Tabs: View, Toggle: View>: View {
    let reveal: PaneReveal
    let room: ToolbarRoom
    @ViewBuilder let tabs: () -> Tabs
    @ViewBuilder let toggle: () -> Toggle

    var body: some View {
        let progress = reveal.progress
        let visibleWidth = max(0, room.operationLogWidth * progress - ToolbarRoom.paneToggleWidth)
        HStack(spacing: 0) {
            if visibleWidth > 0 {
                tabs()
                    .frame(width: progress == 1 ? nil : room.operationLogWidth - ToolbarRoom.paneToggleWidth)
                    .frame(minWidth: 0, idealWidth: visibleWidth, maxWidth: visibleWidth, alignment: .leading)
                    .clipped()
                    .opacity(progress)
                    .allowsHitTesting(progress == 1)
                    .accessibilityHidden(progress < 1)
            }
            toggle()
                .padding(.leading, 5)
        }
    }
}
