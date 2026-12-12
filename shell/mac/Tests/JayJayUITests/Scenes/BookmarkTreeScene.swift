import XCTest

final class BookmarkTreeScene: SceneBase {
    override class var fixtureName: String { "bookmark-tree" }

    func testTreeRevealsNestedBookmarkAndFiltersByFullName() throws {
        let app = try XCTUnwrap(app)
        _ = try waitForDAGRows()
        keyStroke("b", modifiers: [.command, .shift])
        let sheet = app.sheets.firstMatch
        XCTAssertTrue(sheet.staticTexts["feature/auth/login"].waitForExistence(timeout: 5))
        capture(sheet, name: "Flat")
        let mode = sheet.buttons["bookmark-view-mode"]
        let unfocused = NSPredicate(format: "hasKeyboardFocus == NO")
        XCTAssertTrue(unfocused.evaluate(with: mode))
        mode.click()
        let feature = sheet.buttons["bookmark-group-local-feature"]
        XCTAssertTrue(feature.waitForExistence(timeout: 3))
        keyStroke(.escape)
        XCTAssertTrue(sheet.waitForNonExistence(timeout: 5))
        app.terminate()
        app.launch()
        _ = try waitForDAGRows()
        keyStroke("b", modifiers: [.command, .shift])
        XCTAssertTrue(feature.waitForExistence(timeout: 5))
        XCTAssertTrue(unfocused.evaluate(with: mode))
        feature.click()
        sheet.buttons["bookmark-group-local-feature/auth"].click()
        let leaf = sheet.staticTexts["login"]
        XCTAssertTrue(leaf.waitForExistence(timeout: 3))
        XCTAssertTrue(sheet.buttons["bookmark-group-remote-feature"].exists)
        XCTAssertFalse(sheet.buttons["bookmark-group-remote-feature/auth"].exists)
        capture(sheet, name: "Tree")
        feature.click()
        XCTAssertTrue(leaf.waitForNonExistence(timeout: 3))
        let filter = sheet.searchFields["bookmark-filter"]
        XCTAssertFalse(filter.exists)
        let initialTop = feature.frame.minY
        sheet.buttons["bookmark-search"].click()
        XCTAssertTrue(filter.waitForExistence(timeout: 3))
        XCTAssertEqual(feature.frame.minY, initialTop, accuracy: 1)
        keyStroke(.tab)
        let focusMoved = XCTNSPredicateExpectation(predicate: unfocused, object: filter)
        XCTAssertEqual(XCTWaiter().wait(for: [focusMoved], timeout: 3), .completed)
        keyStroke(.escape)
        XCTAssertTrue(filter.waitForNonExistence(timeout: 3))
        XCTAssertTrue(feature.exists)
        keyStroke("f", modifiers: .command)
        XCTAssertTrue(filter.waitForExistence(timeout: 3))
        filter.typeText("login")
        XCTAssertTrue(leaf.waitForExistence(timeout: 3))
        capture(sheet, name: "Search")
        keyStroke(.escape)
        XCTAssertTrue(filter.waitForNonExistence(timeout: 3))
        XCTAssertTrue(feature.waitForExistence(timeout: 3))
        XCTAssertFalse(leaf.exists)
        sheet.buttons["bookmark-search"].click()
        XCTAssertTrue(filter.waitForExistence(timeout: 3))
        filter.typeText("login")
        XCTAssertTrue(leaf.waitForExistence(timeout: 3))
        leaf.rightClick()
        app.menuItems["Filter in DAG"].click()
        XCTAssertTrue(sheet.waitForNonExistence(timeout: 5))
        let head = "bookmarks(exact:\"feature/auth/login\")"
        XCTAssertEqual(app.buttons[AID.Toolbar.revsetBar].value as? String, "\(head) | trunk()..\(head)")
    }
}
