import AppKit
import XCTest

final class ConflictResolutionScene: SceneBase {
    override class var fixtureName: String {
        "conflict"
    }

    /// Ignores the developer's own `ui.merge-editor`.
    override class var launchEnvironment: [String: String] {
        ["JJ_CONFIG": "/dev/null"]
    }

    func testConflictCanBeEditedWithoutOpeningAnotherTool() throws {
        let app = try XCTUnwrap(app)
        let file = fileRows(of: app)
            .matching(NSPredicate(format: "identifier == %@", AID.FileList.row("conflict.swift")))
            .firstMatch
        XCTAssertTrue(file.waitForExistence(timeout: 10), "Expected conflicted file row")
        file.click()

        let diff = app.element(AID.Diff.section)
        XCTAssertTrue(diff.waitForExistence(timeout: 5), "Diff section did not appear")

        let edit = app.popUpButtons[AID.Conflict.resolveInJayJay("conflict.swift")].buttons.firstMatch
        clickCenter(edit, timeout: 10, message: "Expected Edit in JayJay action")

        // Preparation highlights five texts before the sheet opens; on a slow CI runner that outlasts a short fixed wait, so wait for the app's own loading state to clear.
        let preparing = app.element(AID.Conflict.editorPreparing)
        XCTAssertTrue(preparing.waitForNonExistence(timeout: 60), "Conflict editor preparation did not finish")
        let modal = app.staticTexts[AID.Conflict.editorModal]
        XCTAssertTrue(modal.waitForExistence(timeout: 10), "Conflict editor modal did not appear")
        let useBase = app.buttons[AID.ExternalTool.useSource("base")]
        let useLeft = app.buttons[AID.ExternalTool.useSource("left")]
        let useRight = app.buttons[AID.ExternalTool.useSource("right")]
        XCTAssertFalse(useBase.exists, "Base should stay hidden until requested")
        XCTAssertTrue(useLeft.exists, "Left source should be visible by default")
        XCTAssertTrue(useRight.exists, "Right source should be visible by default")
        XCTAssertTrue(useLeft.label.contains("Rebase destination"), useLeft.label)
        XCTAssertTrue(useRight.label.contains("Change being rebased"), useRight.label)
        NSPasteboard.general.clearContents()
        app.buttons["Copy Prompt for Agent"].click()
        capture(app.windows.firstMatch, name: "merge-long-side-name")
        XCTAssertTrue(NSPasteboard.general.string(forType: .string)?.contains("conflict.swift") == true)
        let baseVisibility = app.buttons[AID.ExternalTool.baseVisibility]
        XCTAssertTrue(baseVisibility.waitForExistence(timeout: 5), "Show Base action did not appear")
        baseVisibility.click()
        XCTAssertTrue(useBase.waitForExistence(timeout: 5), "Base source did not appear")
        XCTAssertTrue(useBase.label.contains("Common ancestor"), useBase.label)
        XCTAssertFalse(useLeft.exists, "Base mode should replace the Left source")
        XCTAssertFalse(useRight.exists, "Base mode should replace the Right source")
        baseVisibility.click()
        XCTAssertTrue(useLeft.waitForExistence(timeout: 5), "Left source did not return")
        XCTAssertTrue(useRight.waitForExistence(timeout: 5), "Right source did not return")
        XCTAssertFalse(useBase.exists, "Base source should hide after returning")

        let rawMode = app.element(AID.Conflict.editorRaw)
        XCTAssertTrue(rawMode.waitForExistence(timeout: 5), "Raw result mode did not appear")
        rawMode.click()
        let result = app.element(AID.Conflict.editorResult)
        XCTAssertTrue(result.waitForExistence(timeout: 5), "Conflict result editor did not appear")
        let leftScroll = app.scrollViews.containing(.textView, identifier: AID.Conflict.editorSource("left")).firstMatch
        let rightScroll = app.scrollViews.containing(.textView, identifier: AID.Conflict.editorSource("right")).firstMatch
        try scroll(leftScroll, by: -600, following: [rightScroll.scrollBars.firstMatch])
        try scroll(rightScroll, by: 600, following: [leftScroll.scrollBars.firstMatch])
        let hunkMode = app.element(AID.Conflict.editorHunks)
        hunkMode.click()
        XCTAssertTrue(result.waitForNonExistence(timeout: 5), "Raw editor did not switch back to hunks")
        let filter = app.element(AID.Conflict.unresolvedOnly)
        let first = app.element(AID.Conflict.hunkCard(0))
        clickCenter(app.buttons[AID.Conflict.hunkUse(0, "left")])
        clickCenter(filter)
        XCTAssertTrue(first.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.element(AID.Conflict.hunkCard(1)).exists)
        capture(app.windows.firstMatch, name: "merge-unresolved-only")
        clickCenter(filter)
        let hunks = app.scrollViews[AID.Conflict.editorHunkList]
        hunks.scroll(byDeltaX: 0, deltaY: 800)
        let reset = app.buttons[AID.Conflict.hunkUse(0, "reset")]
        XCTAssertTrue(reset.wait(for: \.isHittable, toEqual: true, timeout: 5))
        capture(app.windows.firstMatch, name: "merge-reset")
        clickCenter(reset)
        XCTAssertTrue(app.buttons[AID.Conflict.hunkUse(0, "left")].isEnabled)
        let both = app.element(AID.Conflict.hunkUse(0, "both"))
        clickCenter(both, timeout: 5, message: "Expected both-side ordering menu")
        let featureFirst = app.menuItems.matching(
            NSPredicate(format: "title BEGINSWITH %@ AND title CONTAINS %@", "Change being rebased", "Rebase destination")
        ).firstMatch
        XCTAssertTrue(featureFirst.waitForExistence(timeout: 5))
        featureFirst.click()
        capture(app.windows.firstMatch, name: "merge-ordered-both")

        let useRightHunk = app.buttons[AID.Conflict.hunkUse(1, "right")]
        XCTAssertTrue(useRightHunk.waitForExistence(timeout: 5), "Per-hunk Accept Right action did not appear")
        useRightHunk.click()

        let save = app.buttons[AID.Conflict.editorSave]
        XCTAssertTrue(save.isEnabled, "Hunk resolution should be saveable")
        save.click()
        XCTAssertTrue(modal.waitForNonExistence(timeout: 10), "Editor did not close after saving")
        let fileURL = try XCTUnwrap(fixtureURL).appendingPathComponent("conflict.swift")
        let saved = try String(contentsOf: fileURL, encoding: .utf8)
        XCTAssertTrue(saved.contains("static let title = \"feature build\"\n    static let title = \"main build\""), saved)
        XCTAssertTrue(saved.contains("let prefix = \"feature hello\""), saved)
    }
}
