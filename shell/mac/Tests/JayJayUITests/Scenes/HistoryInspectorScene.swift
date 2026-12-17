import XCTest

final class HistoryInspectorScene: SceneBase {
    override static var fixtureName: String { "evolog-hide-snapshots" }

    override class var startsWithDefaultLayout: Bool { false }
    override class var additionalLaunchArguments: [String] {
        [
            "-jayjay.windowFrame.repo-window", "\"{{40, 80}, {1360, 740}}\"",
            "-jayjay.sidebarHidden", "NO",
            "-jayjay.operationLogWidth", "320",
            "-jayjay.fileColumnWidth", "260"
        ]
    }

    func testShowEvolutionOpensInspectorAndKeepsFileColumn() throws {
        let app = try XCTUnwrap(app)
        let window = app.windows.firstMatch
        let change = dagRows(of: app).firstMatch
        XCTAssertTrue(change.waitForExistence(timeout: 10))
        let operations = app.element(AID.Panel.operationLog)
        // A narrow display seats the tabs in the pane instead of the toolbar.
        let evolution = app.buttons["inspector.evolution"]
        if evolution.waitForExistence(timeout: 2) {
            keyStroke("u", modifiers: [.command, .shift])
            XCTAssertTrue(evolution.waitForNonExistence(timeout: 5))
        }
        let files = app.element(AID.FileList.column).firstMatch
        XCTAssertTrue(files.waitForExistence(timeout: 5))
        rightClickCenter(change)
        app.windows.menuItems["Show Evolution…"].firstMatch.click()
        let snapshots = app.element(AID.Evolog.hideSnapshots).firstMatch
        XCTAssertTrue(snapshots.waitForExistence(timeout: 5))
        XCTAssertTrue(evolution.waitForExistence(timeout: 5), "The inspector tabs did not appear once the pane finished sliding")
        XCTAssertTrue(evolution.isSelected)
        XCTAssertTrue(files.exists)
        XCTAssertTrue(files.staticTexts["wip2.txt"].firstMatch.exists)
        capture(window, name: "evolution")
        snapshots.click()
        let version = app.element(AID.Evolog.version(3)).firstMatch
        XCTAssertTrue(version.waitForExistence(timeout: 5))
        version.click()
        let banner = app.element(AID.Evolog.comparisonBanner).firstMatch
        XCTAssertTrue(banner.waitForExistence(timeout: 5))
        XCTAssertLessThan(files.frame.maxX, banner.frame.minX)
        XCTAssertLessThan(banner.frame.maxX, version.frame.minX)
        XCTAssertTrue(files.staticTexts["wip2.txt"].firstMatch.exists)
        XCTAssertTrue(app.element(AID.Evolog.preview).firstMatch.waitForExistence(timeout: 5))
        capture(window, name: "comparison")
        dagRows(of: app).element(boundBy: 1).click()
        XCTAssertTrue(banner.waitForNonExistence(timeout: 5))
        let list = app.element(AID.Evolog.entryList).firstMatch
        let next = list.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'add feature' OR value CONTAINS 'add feature'")).firstMatch
        XCTAssertTrue(next.waitForExistence(timeout: 5))
        XCTAssertTrue(evolution.isSelected)
        capture(window, name: "next-change")
        clickCenter(change, message: "Working copy missing after switching changes")
        XCTAssertTrue(version.waitForExistence(timeout: 5))
        version.click()
        XCTAssertTrue(banner.waitForExistence(timeout: 5))
        app.element(AID.FileList.row("wip2.txt")).firstMatch.click()
        XCTAssertTrue(banner.waitForNonExistence(timeout: 5))
        XCTAssertTrue(snapshots.exists)
        version.click()
        let preview = app.element(AID.Evolog.preview).firstMatch
        XCTAssertTrue(preview.waitForExistence(timeout: 5))
        clickCenter(preview, message: "Version diff missing before Escape")
        keyStroke(.escape)
        XCTAssertTrue(operations.waitForExistence(timeout: 5))
        XCTAssertFalse(banner.exists)
        capture(window, name: "operations")
        operations.staticTexts.matching(identifier: "snapshot working copy").element(boundBy: 1).click()
        XCTAssertTrue(restoreIsEnabled(in: app))
        evolution.click()
        XCTAssertTrue(snapshots.waitForExistence(timeout: 5))
        keyStroke("u", modifiers: [.command, .shift])
        XCTAssertTrue(evolution.waitForNonExistence(timeout: 5))
        keyStroke("u", modifiers: [.command, .shift])
        XCTAssertTrue(operations.waitForExistence(timeout: 5))
        XCTAssertFalse(restoreIsEnabled(in: app), "The reopened log kept the operation picked before it closed")
        evolution.click()
        XCTAssertTrue(snapshots.waitForExistence(timeout: 5))
        keyStroke("u", modifiers: [.command, .shift])
        keyStroke("u", modifiers: [.command, .shift])
        XCTAssertTrue(operations.waitForExistence(timeout: 5))
        keyStroke("u", modifiers: [.command, .shift])
    }

    private func restoreIsEnabled(in app: XCUIApplication) -> Bool {
        app.menuBars.menuBarItems["Edit"].click()
        defer { keyStroke(.escape) }
        let restore = app.menuItems["Restore Selected Operation"]
        return restore.waitForExistence(timeout: 3) && restore.isEnabled
    }
}
