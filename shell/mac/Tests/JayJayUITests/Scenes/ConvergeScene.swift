import XCTest

final class ConvergeScene: SceneBase {
    override class var fixtureName: String {
        "converge-light"
    }

    override class var additionalLaunchArguments: [String] {
        ["-jayjay.appearanceMode", "light", "-jayjay.interfaceFontSize", "12", "-jayjay.interfaceFontFamily", "system"]
    }

    func testChooseAndConverge() throws {
        let app = try XCTUnwrap(app)
        let target = dagRows(of: app).matching(NSPredicate(format: "value CONTAINS %@", "Handle missing configuration")).firstMatch
        XCTAssertTrue(target.waitForExistence(timeout: 10))
        rightClickCenter(target)
        let entry = app.menuItems["Resolve Divergent Change…"]
        XCTAssertTrue(entry.waitForExistence(timeout: 5))
        entry.click()
        let sheet = app.sheets.firstMatch
        let apply = sheet.buttons[AID.Converge.apply]
        XCTAssertTrue(apply.waitForExistence(timeout: 10))
        XCTAssertFalse(apply.isEnabled)
        let changedFile = sheet.buttons[AID.Converge.changedFile("configuration.txt")]
        XCTAssertTrue(changedFile.waitForExistence(timeout: 10))
        capture(sheet, name: "converge-sheet")
        changedFile.click()
        XCTAssertTrue(sheet.descendants(matching: .any)[AID.Diff.section].waitForExistence(timeout: 10))
        capture(sheet, name: "converge-changes")
        changedFile.click()
        sheet.buttons[AID.Converge.keep("A")].click()
        XCTAssertTrue(apply.isEnabled)
        sheet.buttons[AID.Converge.editDescription].click()
        let editor = sheet.textViews[AID.Converge.customDescription]
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        editor.click()
        editor.typeKey("a", modifierFlags: .command)
        paste("Configuration converged")
        XCTAssertTrue(apply.isEnabled)
        capture(app.windows.firstMatch, name: "converge-window")
        capture(sheet, name: "converge-ready")
        sheet.scrollViews.firstMatch.scroll(byDeltaX: 0, deltaY: -500)
        capture(sheet, name: "converge-effects")

        apply.click()
        XCTAssertTrue(sheet.waitForNonExistence(timeout: 10))
        let successor = dagRows(of: app).matching(NSPredicate(format: "value CONTAINS %@", "Configuration converged")).firstMatch
        XCTAssertTrue(successor.waitForExistence(timeout: 10))
        XCTAssertTrue(successor.isSelected)
        rightClickCenter(successor)
        XCTAssertFalse(app.menuItems["Resolve Divergent Change…"].exists)
        keyStroke(.escape)
    }

    func testConvergeAndResolveFromDetailOpensMergeEditor() throws {
        let app = try XCTUnwrap(app)
        app.terminate()
        let conflictPath = Self.fixtureRoot.appendingPathComponent("converge-conflict").path
        app.launchArguments = app.launchArguments.map { $0 == fixtureURL?.path ? conflictPath : $0 }
        app.launch()
        let target = dagRows(of: app).matching(NSPredicate(format: "value CONTAINS %@", "Tune settings")).firstMatch
        XCTAssertTrue(target.waitForExistence(timeout: 10))
        target.click()
        let resolve = app.buttons[AID.Converge.detailResolve]
        XCTAssertTrue(resolve.waitForExistence(timeout: 10))
        resolve.click()
        let sheet = app.sheets.firstMatch
        let apply = sheet.buttons[AID.Converge.apply]
        XCTAssertTrue(apply.waitForExistence(timeout: 10))
        XCTAssertEqual(apply.label, "Converge & Resolve")
        apply.click()
        XCTAssertTrue(apply.waitForNonExistence(timeout: 10))
        XCTAssertTrue(app.staticTexts[AID.Conflict.editorModal].waitForExistence(timeout: 20), "Merge editor did not open")
    }
}
