import AppKit
import XCTest

final class RepositoryPickerPinningScene: SceneBase {
    override class var fixtureName: String {
        "picker"
    }

    override class var repositoryStoreFixtureName: String {
        "repositories-picker-pinning.json"
    }

    func testRepositoryAliasChangesWindowTitleAndClearsToFolderName() throws {
        let app = try XCTUnwrap(app)
        let aliased = "JJ configs / default"
        for (oldTitle, alias, newTitle) in [("picker", "JJ configs", aliased), (aliased, "", "picker")] {
            openRepositoryTitlePicker(in: app.windows[oldTitle])
            app.buttons[AID.Picker.row("edit-alias")].click()
            let sheet = app.sheets.firstMatch
            XCTAssertTrue(sheet.staticTexts["Edit Repository Alias"].waitForExistence(timeout: 5))
            let field = sheet.textFields["picker"].firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 5))
            field.click()
            field.typeKey("a", modifierFlags: .command)
            if alias.isEmpty {
                field.typeKey(.delete, modifierFlags: [])
            } else {
                field.typeText(alias)
            }
            XCTAssertEqual(field.value as? String, alias)
            sheet.buttons["Save"].click()
            let window = app.windows[newTitle]
            XCTAssertTrue(window.waitForExistence(timeout: 5))
            if !alias.isEmpty { capture(window, name: "Repository alias") }
        }
    }

    func testPinCurrentRepositoryAndUnpinClosedRepository() throws {
        let app = try XCTUnwrap(app)
        let repoWindow = app.windows["picker"]
        let currentPath = try XCTUnwrap(fixtureURL).resolvingSymlinksInPath().path
        XCTAssertTrue(repoWindow.waitForExistence(timeout: 5))

        for action in ["Pin", "Unpin"] {
            openRepositoryTitlePicker(in: repoWindow)
            let row = app.element(AID.Picker.row("repo-\(currentPath)")).firstMatch
            XCTAssertTrue(row.waitForExistence(timeout: 5))
            row.rightClick()
            let item = app.menuItems[action]
            XCTAssertTrue(item.waitForExistence(timeout: 5))
            capture(repoWindow, name: "Repository picker - \(action)")
            item.click()
            XCTAssertTrue(row.waitForNonExistence(timeout: 5))
            XCTAssertEqual(app.windows.count, 1)
        }

        openRepositoryTitlePicker(in: repoWindow)
        let closedRow = app.buttons.matching(NSPredicate(
            format: "identifier BEGINSWITH %@ AND identifier ENDSWITH %@",
            AID.Picker.row("repo-"),
            "/formats"
        )).firstMatch
        XCTAssertTrue(closedRow.waitForExistence(timeout: 5))
        closedRow.rightClick()
        let unpin = app.menuItems["Unpin"]
        XCTAssertTrue(unpin.waitForExistence(timeout: 5))
        unpin.click()
        XCTAssertTrue(closedRow.waitForNonExistence(timeout: 5))
        openRepositoryTitlePicker(in: repoWindow)
        XCTAssertFalse(closedRow.exists)
        keyStroke(.escape)
        XCTAssertEqual(app.windows.count, 1)
    }

    func testWorkspaceRowMenuCopiesWorkspacePath() throws {
        let app = try XCTUnwrap(app)
        let repoWindow = app.windows["picker"]
        XCTAssertTrue(repoWindow.waitForExistence(timeout: 5))

        openRepositoryTitlePicker(in: repoWindow)
        let row = app.element(AID.Picker.row("ws-feature")).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 5), "feature workspace row missing")
        row.rightClick()
        XCTAssertTrue(app.menuItems["Open in New Window"].waitForExistence(timeout: 3), "\"Open in New Window\" menu item missing")
        NSPasteboard.general.clearContents()
        app.menuItems["Copy Path"].click()

        let expected = Self.fixtureRoot.appendingPathComponent("picker-feature").resolvingSymlinksInPath().path
        let copied = try XCTUnwrap(NSPasteboard.general.string(forType: .string), "nothing copied")
        XCTAssertEqual(URL(fileURLWithPath: copied).resolvingSymlinksInPath().path, expected)
        keyStroke(.escape)
        XCTAssertEqual(app.windows.count, 1)
    }
}
