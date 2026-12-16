import AppKit
import XCTest

final class WorkspaceSwitchScene: SceneBase {
    override class var fixtureName: String {
        "workspace-switch"
    }

    func testEachTitleHalfOpensItsOwnPicker() throws {
        let app = try XCTUnwrap(app)
        let source = app.windows[Self.fixtureName]
        let workspaceRow = app.element(AID.Picker.row("ws-first")).firstMatch
        let repositoryAction = app.buttons[AID.Picker.row("repo-list")].firstMatch

        openRepositoryTitlePicker(in: source)
        XCTAssertTrue(repositoryAction.waitForExistence(timeout: 5))
        XCTAssertFalse(workspaceRow.exists, "Repository picker lists workspaces")
        capture(source, name: "Repository picker")

        openWorkspaceTitlePicker(in: source)
        XCTAssertTrue(workspaceRow.waitForExistence(timeout: 5), "Clicking the other half closed the picker instead of switching it")
        XCTAssertFalse(repositoryAction.exists, "Workspace picker lists repository actions")
        capture(source, name: "Workspace picker")

        openWorkspaceTitlePicker(in: source)
        XCTAssertTrue(workspaceRow.waitForNonExistence(timeout: 5), "Clicking the same half again must close the picker")
    }

    func testPickerFiltersWorkspaceWithoutSwitching() throws {
        let app = try XCTUnwrap(app)
        let source = app.windows[Self.fixtureName]
        let bar = app.buttons[AID.Toolbar.revsetBar]
        for name in ["first", "default"] {
            openWorkspaceTitlePicker(in: source)
            let row = app.element(AID.Picker.row("ws-\(name)")).firstMatch
            rightClickCenter(row)
            let filter = app.menuItems["Filter by This Workspace"]
            XCTAssertTrue(filter.waitForExistence(timeout: 3))
            filter.click()

            XCTAssertTrue(row.waitForNonExistence(timeout: 5), "Filtering did not dismiss the picker")
            let filtered = NSPredicate(format: "value == %@", "::\(name)@")
            XCTAssertEqual(
                XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: filtered, object: bar)], timeout: 5),
                .completed
            )
            XCTAssertTrue(source.exists, "Filtering switched workspaces")
            XCTAssertEqual(app.windows.count, 1)
        }
    }

    func testSwitchPreservesUnsavedDrafts() throws {
        let app = try XCTUnwrap(app)
        let summary = app.textFields[AID.CommitBox.summary]
        let body = app.textViews[AID.CommitBox.draft]
        XCTAssertTrue(summary.waitForExistence(timeout: 10))
        summary.click()
        keyStroke("a", modifiers: [.command])
        paste("Draft in default workspace")
        body.click()
        paste("Default body")
        XCTAssertEqual(summary.value as? String, "Draft in default workspace")
        XCTAssertEqual(body.value as? String, "Default body")

        openWorkspaceTitlePicker(in: app.windows[Self.fixtureName])
        app.buttons[AID.Picker.row("ws-first")].click()
        XCTAssertTrue(app.windows["workspace-switch-first"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.windows.count, 1)
        XCTAssertTrue(summary.waitForExistence(timeout: 10))
        summary.click()
        keyStroke("a", modifiers: [.command])
        paste("Draft in first workspace")
        body.click()
        paste("First body")
        XCTAssertEqual(summary.value as? String, "Draft in first workspace")
        XCTAssertEqual(body.value as? String, "First body")

        openWorkspaceTitlePicker(in: app.windows["workspace-switch-first"])
        app.buttons[AID.Picker.row("ws-default")].click()
        XCTAssertTrue(app.windows[Self.fixtureName].waitForExistence(timeout: 10))
        XCTAssertTrue(summary.waitForExistence(timeout: 10))
        let defaultDraft = NSPredicate(format: "value == %@", "Draft in default workspace")
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: defaultDraft, object: summary)], timeout: 10), .completed)
        XCTAssertEqual(body.value as? String, "Default body")

        openWorkspaceTitlePicker(in: app.windows[Self.fixtureName])
        app.buttons[AID.Picker.row("ws-first")].click()
        XCTAssertTrue(app.windows["workspace-switch-first"].waitForExistence(timeout: 10))
        let firstDraft = NSPredicate(format: "value == %@", "Draft in first workspace")
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: firstDraft, object: summary)], timeout: 10), .completed)
        XCTAssertEqual(body.value as? String, "First body")
        XCTAssertEqual(app.windows.count, 1)
    }

    func testFailedSwitchKeepsSourceWorkspace() throws {
        let app = try XCTUnwrap(app)
        let source = app.windows[Self.fixtureName]
        let summary = app.textFields[AID.CommitBox.summary]
        XCTAssertTrue(summary.waitForExistence(timeout: 10))
        summary.click()
        keyStroke("a", modifiers: [.command])
        paste("Draft before failed switch")

        openWorkspaceTitlePicker(in: source)
        let broken = app.buttons[AID.Picker.row("ws-broken")]
        XCTAssertTrue(broken.waitForExistence(timeout: 5))
        broken.click()

        let errorSheet = app.sheets.firstMatch
        XCTAssertTrue(errorSheet.waitForExistence(timeout: 10))
        XCTAssertTrue(errorSheet.staticTexts["Operation failed"].exists)
        XCTAssertTrue(source.exists)
        XCTAssertEqual(app.windows.count, 1)
        errorSheet.buttons["OK"].click()
        XCTAssertEqual(summary.value as? String, "Draft before failed switch")
    }

    func testExplicitNewWindowAndAlreadyOpenWorkspace() throws {
        let app = try XCTUnwrap(app)
        let source = app.windows[Self.fixtureName]
        XCTAssertTrue(source.waitForExistence(timeout: 10))
        openWorkspaceTitlePicker(in: source)
        app.buttons[AID.Picker.row("ws-first")].rightClick()
        app.menuItems["Open in New Window"].click()
        XCTAssertTrue(app.windows["workspace-switch-first"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.windows.count, 2)

        try activateWindow(named: Self.fixtureName, in: app)
        openWorkspaceTitlePicker(in: source)
        app.buttons[AID.Picker.row("ws-first")].click()
        XCTAssertTrue(source.exists)
        XCTAssertEqual(app.windows.count, 2)

        try activateWindow(named: Self.fixtureName, in: app)
        source.buttons[XCUIIdentifierCloseWindow].click()
        XCTAssertTrue(source.waitForNonExistence(timeout: 10))
        openWorkspaceTitlePicker(in: app.windows["workspace-switch-first"])
        XCUIElement.perform(withKeyModifiers: .option) {
            app.buttons[AID.Picker.row("ws-default")].click()
        }
        XCTAssertTrue(app.windows[Self.fixtureName].waitForExistence(timeout: 10))
        XCTAssertEqual(app.windows.count, 2)
    }
}
