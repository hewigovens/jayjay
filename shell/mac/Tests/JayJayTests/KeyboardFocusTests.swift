import AppKit
@testable import JayJay
import SwiftUI
import XCTest

@MainActor
final class KeyboardFocusTests: XCTestCase {
    func testTabCyclesRegisteredStopsAndWraps() {
        let focus = KeyboardFocus()
        var activated: [KeyboardFocusStop] = []
        focus.register(.fileList, token: UUID()) { activated.append(.fileList) }
        focus.register(.refresh, token: UUID()) { activated.append(.refresh) }
        focus.register(.filterToggle, token: UUID()) { activated.append(.filterToggle) }

        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(activated, [.fileList])
        XCTAssertNil(focus.control)
        focus.activePane = .fileColumn
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.control, .filterToggle)
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.control, .refresh)
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.space)))
        XCTAssertEqual(activated, [.fileList, .refresh])
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.activePane, .dag)
        XCTAssertNil(focus.control)
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab, modifiers: .shift)))
        XCTAssertEqual(focus.control, .refresh)
    }

    func testFocusPaneActivatesTheFileListAndReturnsToTheGraph() {
        let focus = KeyboardFocus()
        var activated = 0
        focus.register(.fileList, token: UUID()) {
            activated += 1
            focus.activePane = .fileColumn
        }
        focus.register(.refresh, token: UUID()) {}
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        focus.activePane = .fileColumn
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.control, .refresh)

        focus.focusPane(.dag)
        XCTAssertEqual(focus.activePane, .dag)
        XCTAssertNil(focus.control)
        focus.focusPane(.fileColumn)
        XCTAssertEqual(activated, 2)
        XCTAssertEqual(focus.activePane, .fileColumn)
    }

    func testAnOpenPanelTakesTheControlsItCoversOutOfTheTabCycle() {
        let focus = KeyboardFocus()
        for stop in [KeyboardFocusStop.fileList, .treeToggle, .expandDescription, .editDiff, .markReviewed, .terminal] {
            focus.register(stop, token: UUID()) {}
        }
        focus.activePane = .fileColumn
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.control, .treeToggle)

        var isOpen = true
        focus.openPanel(id: UUID()) { isOpen = false }
        XCTAssertEqual(focus.control, .expandDescription)
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.control, .editDiff)
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.control, .terminal)

        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.escape)))
        XCTAssertFalse(isOpen)
    }

    func testHiddenSidebarLeavesTheTabCycleAndGivesUpFocus() {
        let focus = KeyboardFocus()
        var activated: [KeyboardFocusStop] = []
        focus.register(.fileList, token: UUID()) {
            activated.append(.fileList)
            focus.activePane = .fileColumn
        }
        focus.register(.commitSummary, token: UUID()) {}
        focus.register(.refresh, token: UUID()) {}
        focus.register(.terminal, token: UUID()) {}

        focus.isSidebarHidden = true
        XCTAssertEqual(focus.activePane, .fileColumn, "j/k must not drive a pane nobody can see")
        focus.activePane = .dag
        XCTAssertEqual(focus.activePane, .fileColumn)

        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.control, .terminal, "the sync buttons leave with the sidebar")
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertNil(focus.control)
        XCTAssertEqual(activated, [.fileList], "the wrap-around must skip the hidden pane and its inputs")

        focus.isSidebarHidden = false
        focus.focusInput(.commitSummary)
        XCTAssertEqual(focus.control, .commitSummary)
        focus.isSidebarHidden = true
        XCTAssertNil(focus.control)
    }

    func testTabFromAnAbsentStopKeepsItsPlaceInTheCycle() {
        let focus = KeyboardFocus()
        focus.register(.expandDescription, token: UUID()) {}
        focus.register(.terminal, token: UUID()) {}
        focus.isSidebarHidden = true

        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(focus.control, .expandDescription)
        focus.activePane = .fileColumn
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab, modifiers: .shift)))
        XCTAssertEqual(focus.control, .terminal)
    }

    func testPaneChangesAndUnregisteringClearTheFocusedControl() {
        let focus = KeyboardFocus()
        let token = UUID()
        focus.register(.terminal, token: token) {}
        focus.handleKey(Self.key(KeyCode.tab))
        XCTAssertEqual(focus.control, .terminal)
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.escape)))
        XCTAssertNil(focus.control)
        XCTAssertFalse(focus.handleKey(Self.key(KeyCode.escape)))

        focus.handleKey(Self.key(KeyCode.tab))
        focus.activePane = .fileColumn
        XCTAssertNil(focus.control)

        focus.handleKey(Self.key(KeyCode.tab))
        focus.unregister(.terminal, token: UUID())
        XCTAssertEqual(focus.control, .terminal, "a stale token must not remove a live registration")
        focus.unregister(.terminal, token: token)
        XCTAssertNil(focus.control)
    }

    func testRegisteredViewUsesUpdatedInputs() {
        let focus = KeyboardFocus()
        let model = RegistrationModel()
        let host = NSHostingView(rootView: RegistrationView(model: model).environment(focus))
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.borderless], backing: .buffered, defer: false
        )
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        runUntilMainRunLoopWaits()
        model.paths = ["new.txt"]
        model.selected = "new.txt"
        host.layoutSubtreeIfNeeded()
        runUntilMainRunLoopWaits()

        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertEqual(model.activatedPaths, ["new.txt"])
        XCTAssertEqual(model.selected, "new.txt")
    }

    func testTabFocusesInputsWithoutConsumingTheirTextCommands() {
        let focus = KeyboardFocus()
        var focused: [KeyboardFocusStop] = []
        for stop in [KeyboardFocusStop.commitSummary, .commitDescription] {
            focus.register(stop, token: UUID()) { focused.append(stop) }
        }
        for stop in [KeyboardFocusStop.commitSummary, .commitDescription] {
            XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
            XCTAssertEqual(focus.control, stop)
            XCTAssertEqual(focused.last, stop)
            XCTAssertFalse(focus.handleKey(Self.key(KeyCode.space)))
            XCTAssertFalse(focus.handleKey(Self.key(KeyCode.returnKey)))
        }
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab, modifiers: .shift)))
        XCTAssertEqual(focus.control, .commitSummary)
        focus.updateInputFocus(.commitDescription, isFocused: false)
        XCTAssertEqual(focus.control, .commitSummary)
    }

    func testDiffEditSuspendsTraversalAndControlActivation() {
        let focus = KeyboardFocus()
        var activated = false
        focus.register(.refresh, token: UUID()) { activated = true }
        focus.handleKey(Self.key(KeyCode.tab))
        focus.isSuspended = true
        focus.updateInputFocus(.commitSummary, isFocused: true)
        XCTAssertNil(focus.control)
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)), "Tab is swallowed rather than handed to the key-view loop")
        XCTAssertNil(focus.control)
        XCTAssertFalse(focus.handleKey(Self.key(KeyCode.space)))
        XCTAssertFalse(activated)
        focus.isSuspended = false
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.tab)))
        XCTAssertTrue(focus.handleKey(Self.key(KeyCode.space)))
        XCTAssertTrue(activated)
    }

    private static func key(_ keyCode: UInt16, modifiers: NSEvent.ModifierFlags = []) -> NSEvent {
        NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: modifiers, timestamp: 0, windowNumber: 0,
            context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: false, keyCode: keyCode
        )!
    }
}

@MainActor @Observable
private final class RegistrationModel {
    var paths = ["old.txt"]
    var selected = "old.txt"
    var activatedPaths: [String] = []
}

private struct RegistrationView: View {
    let model: RegistrationModel

    var body: some View {
        let paths = model.paths
        Text(paths.joined(separator: ","))
            .keyboardFocusStop(.fileList) {
                model.activatedPaths = paths
                if !paths.contains(model.selected), let first = paths.first {
                    model.selected = first
                }
            }
    }
}
