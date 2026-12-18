import XCTest

final class WorkspaceTabsScene: SceneBase {
    override class var fixtureName: String {
        "workspace-switch"
    }

    override class var repositoryStoreFixtureName: String {
        "repositories-simple.json"
    }

    override class var startsWithDefaultLayout: Bool {
        false
    }

    override class var additionalLaunchArguments: [String] {
        // The tab bar's + button sits at the window's right edge, which must stay on CI's 1024-point display.
        ["-jayjay.workspaceTabs", "YES", "-jayjay.windowFrame.repo-window", "\"{{12, 60}, {1000, 640}}\"", "-jayjay.sidebarHidden", "NO"]
    }

    func testWorkspacesOfOneRepositoryShareAWindow() throws {
        let app = try XCTUnwrap(app)
        let source = app.windows[Self.fixtureName]
        XCTAssertTrue(source.waitForExistence(timeout: 10))
        openWorkspaceTitlePicker(in: source)
        app.buttons[AID.Picker.row("ws-first")].rightClick()
        app.menuItems["Open in New Tab"].click()
        let opened = app.windows["workspace-switch-first"]
        XCTAssertTrue(opened.waitForExistence(timeout: 10))
        XCTAssertEqual(app.windows.count, 1, "The workspace opened in its own window")
        let tabs = app.tabGroups.tabs
        XCTAssertTrue(tabs["first"].waitForExistence(timeout: 10), "The tab is not named after its workspace")
        XCTAssertEqual(tabs.allElementsBoundByIndex.map(\.title), ["default", "first"])

        app.tabGroups.buttons["new tab"].click()
        let menu = app.menus.containing(.menuItem, identifier: "broken").firstMatch
        XCTAssertTrue(menu.waitForExistence(timeout: 3), "The New Tab menu leaves out a workspace that is not open")
        capture(opened, name: "workspace-tabs")
        menu.menuItems["New Workspace…"].click()
        let cancel = opened.sheets.buttons["Cancel"]
        XCTAssertTrue(cancel.waitForExistence(timeout: 5), "New Workspace… did not ask in the tab that showed the menu")
        cancel.click()
        XCTAssertTrue(cancel.waitForNonExistence(timeout: 5))

        let frame = opened.frame
        tabs["default"].doubleClick()
        XCTAssertTrue(source.waitForExistence(timeout: 5), "Clicking a tab did not show its workspace")
        XCTAssertFalse(
            XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in source.frame != frame }, object: nil)], timeout: 2) == .completed,
            "Double-clicking a tab zoomed the window"
        )

        openRepositoryTitlePicker(in: source)
        app.buttons.matching(NSPredicate(format: "identifier ENDSWITH %@", "/simple")).firstMatch.click()
        XCTAssertTrue(app.windows["simple"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.windows.count, 2, "Another repository joined the tabs")

        try activateWindow(named: Self.fixtureName, in: app)
        keyStroke("w", modifiers: [.command])
        XCTAssertTrue(opened.waitForExistence(timeout: 5), "Closing a tab did not show the one left")
        XCTAssertTrue(source.waitForNonExistence(timeout: 5))
    }
}
