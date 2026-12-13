import AppKit
import JayJayCore

public final class NativeDiffContextCoordinator: NSObject, NSTextViewDelegate {
    var onExpandContext: ((ContextExpansionRequest) -> Void)?
    var selectionRenderCache: SelectionRenderCache?
    var stackedRender: StackedRender?
    weak var stackedCache: StackedDiffViewCache?
    var stackedPath: String?
    var stackedGutter: NativeDiffGutterRenderContext?

    struct StackedRender: Equatable {
        let locale: Locale
        let lines: [DiffLine]
        let groups: [ChangeGroup]
        let reviewStates: [UInt32: DiffGutterHunkReviewState]?
        let notes: [Int: [DiffReviewNoteSummary]]
        let showsNoteColumn: Bool
        let compactGutterWidth: Bool
        let showsChangeMarkers: Bool
        let enablesContextExpansion: Bool
        let theme: DiffColors
        let typography: DiffTypography
        let selection: ClosedRange<Int>?
    }

    struct SelectionRenderCache {
        struct Identity: Equatable {
            let contentGeneration: UInt64
            let reserveNoteColumn: Bool
            let compactGutterWidth: Bool
            let enablesContextExpansion: Bool
            let resetSelectionGeneration: UInt64
            let revealFeedback: ContextExpansionReveal?
            let theme: DiffColors
            let typography: DiffTypography
            let reduceMotion: Bool
            let fitsContent: Bool
            let currentSelectedLineRange: ClosedRange<Int>?
        }

        let identity: Identity
        let gutterContext: NativeDiffGutterRenderContext
        let groupsByIndex: [UInt32: ChangeGroup]
    }

    public func textView(
        _ textView: NSTextView,
        clickedOnLink link: Any,
        at charIndex: Int
    ) -> Bool {
        guard let request = DiffContextExpansionLink.request(from: link),
              let onExpandContext
        else { return false }
        onExpandContext(request)
        return true
    }
}
