import XCTest

final class DescriptionHeightScene: SceneBase {
    override class var fixtureName: String {
        "description-height"
    }

    override class var additionalLaunchArguments: [String] {
        ["fontSize", "interfaceFontSize", "fontFamily", "interfaceFontFamily"].flatMap { ["-jayjay.\($0)", ""] }
    }

    func testResetZoomRestoresFirstLaunchSizeFromShortcutAndPalette() throws {
        let app = try XCTUnwrap(app)
        select("Short description", in: app)
        let title = app.staticTexts[AID.Detail.descriptionTitle].firstMatch
        let defaultHeight = title.frame.height
        XCTAssertGreaterThan(defaultHeight, 0)

        keyStroke("-", modifiers: .command)
        let smaller = NSPredicate { _, _ in title.frame.height < defaultHeight }
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: smaller, object: nil)], timeout: 3), .completed)
        keyStroke("0", modifiers: .command)
        let restored = NSPredicate { _, _ in abs(title.frame.height - defaultHeight) < 0.5 }
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: restored, object: nil)], timeout: 3), .completed)

        keyStroke("-", modifiers: .command)
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: smaller, object: nil)], timeout: 3), .completed)
        keyStroke("p", modifiers: [.command, .shift])
        let field = app.textFields[AID.Palette.textField]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.click()
        paste("Reset Zoom")
        let reset = app.element(AID.Palette.item("Reset Zoom")).firstMatch
        XCTAssertTrue(reset.waitForExistence(timeout: 3))
        reset.click()
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: restored, object: nil)], timeout: 3), .completed)
    }

    func testDescriptionFitsContentAndCapsLongBodies() throws {
        let app = try XCTUnwrap(app)
        select("Short description", in: app)
        let description = app.element(AID.Detail.description).firstMatch
        let short = description.frame.height
        let toggle = app.buttons[AID.Detail.descriptionExpansion]
        XCTAssertTrue(toggle.waitForExistence(timeout: 5), "The toggle also expands the metadata, so it is always offered")
        XCTAssertGreaterThan(short, 0)

        select("Multiline description", in: app)
        XCTAssertGreaterThan(description.frame.height, short)

        select("Wrapped description", in: app)
        XCTAssertGreaterThan(description.frame.height, short)

        select("Long description", in: app)
        let file = app.element(AID.FileList.row("wip1.txt")).firstMatch
        XCTAssertTrue(file.waitForExistence(timeout: 5))
        let headerTitle = app.staticTexts[AID.Detail.descriptionTitle].firstMatch
        XCTAssertLessThan(headerTitle.frame.minX, file.frame.maxX, "The change header does not span the file list")
        XCTAssertGreaterThan(file.frame.minY, headerTitle.frame.maxY, "The file list starts beside the change header instead of below it")
        file.click()
        let diff = app.textViews[AID.Diff.text].firstMatch
        XCTAssertTrue(diff.waitForExistence(timeout: 10))
        let scroll = app.scrollViews[AID.Detail.descriptionBody]
        let compactHeight = scroll.frame.height
        XCTAssertGreaterThan(compactHeight, 0)
        XCTAssertLessThanOrEqual(compactHeight, file.frame.height)
        XCTAssertTrue(scroll.exists, "Long descriptions must scroll")
        capture(app.windows.firstMatch, name: "Compact description")
        let diffTop = diff.frame.minY
        let titleTop = headerTitle.frame.minY
        toggle.click()
        let panelCard = app.element(AID.Detail.detailsCard).firstMatch
        XCTAssertTrue(panelCard.waitForExistence(timeout: 5))
        XCTAssertGreaterThan(scroll.frame.maxY, diffTop, "A description that overflows the header opens over the diff")
        XCTAssertEqual(diff.frame.minY, diffTop, accuracy: 1)
        XCTAssertEqual(headerTitle.frame.minY, titleTop, accuracy: 1)
        capture(app.windows.firstMatch, name: "Long description in a panel")
        diff.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.97)).click()
        XCTAssertTrue(panelCard.exists, "The diff stays usable while the panel is open")
        scroll.click()
        keyStroke(.escape)
        XCTAssertTrue(panelCard.waitForNonExistence(timeout: 5))
        XCTAssertEqual(scroll.frame.height, compactHeight, accuracy: 1)
        XCTAssertEqual(toggle.label, "Expand description")
        select("Short description", in: app)
        XCTAssertEqual(description.frame.height, short, accuracy: 1)
        XCTAssertTrue(toggle.exists)
        toggle.click()
        let card = app.element(AID.Detail.detailsCard).firstMatch
        XCTAssertTrue(card.waitForExistence(timeout: 5))
        XCTAssertGreaterThanOrEqual(card.frame.minY, headerTitle.frame.maxY)
        XCTAssertTrue(app.element(AID.Detail.commitId).firstMatch.exists)
        capture(app.windows.firstMatch, name: "Short description with details")
        XCTAssertEqual(toggle.label, "Collapse description")
        select("Long description", in: app)
        XCTAssertEqual(scroll.frame.height, compactHeight, accuracy: 1)
        XCTAssertEqual(toggle.label, "Expand description")
    }

    func testAutoExpandOpensLongDescriptionsInAPanel() throws {
        let app = try XCTUnwrap(app)
        select("Long description", in: app)
        let diff = app.textViews[AID.Diff.text].firstMatch
        XCTAssertTrue(diff.waitForExistence(timeout: 10))
        let diffTop = diff.frame.minY
        select("Short description", in: app)
        keyStroke("p", modifiers: [.command, .shift])
        let field = app.textFields[AID.Palette.textField]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.click()
        paste("Toggle Auto-expand")
        keyStroke(.return)
        let card = app.element(AID.Detail.detailsCard).firstMatch
        XCTAssertTrue(card.waitForExistence(timeout: 5))
        XCTAssertGreaterThanOrEqual(diff.frame.minY, card.frame.maxY, "A short description expands in the header")

        select("Long description", in: app)
        let scroll = app.scrollViews[AID.Detail.descriptionBody]
        let opened = NSPredicate { _, _ in scroll.frame.maxY > diffTop }
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: opened, object: nil)], timeout: 5), .completed)
        XCTAssertEqual(diff.frame.minY, diffTop, accuracy: 1, "The panel opens over the diff instead of pushing it down")
        keyStroke(.escape)
        XCTAssertTrue(card.waitForNonExistence(timeout: 5))
        XCTAssertEqual(diff.frame.minY, diffTop, accuracy: 1)

        diff.click()
        keyStroke("i", modifiers: [.command])
        XCTAssertTrue(card.waitForExistence(timeout: 5))
        keyStroke("i", modifiers: [.command])
        XCTAssertTrue(card.waitForNonExistence(timeout: 5))
        keyStroke("i", modifiers: [.command])
        XCTAssertTrue(card.waitForExistence(timeout: 5))
        keyStroke("f", modifiers: [.command])
        XCTAssertTrue(card.waitForNonExistence(timeout: 5), "Find opens in the diff, so the panel makes way")
        keyStroke(.escape)

        app.buttons[AID.FileList.filterToggle].click()
        let filter = app.element(AID.FileList.filterField).firstMatch
        XCTAssertTrue(filter.waitForExistence(timeout: 5))
        paste("a")
        keyStroke("i", modifiers: [.command])
        XCTAssertTrue(card.waitForExistence(timeout: 5))
        keyStroke("v", modifiers: [.command])
        keyStroke(.escape)
        XCTAssertTrue(card.waitForNonExistence(timeout: 5))
        XCTAssertEqual(filter.value as? String, "a", "Typing must not reach the filter under the panel")
    }

    private func select(_ subject: String, in app: XCUIApplication) {
        let row = dagRows(of: app).matching(NSPredicate(format: "value CONTAINS %@", subject)).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10))
        row.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.65)).click()
        let text = app.staticTexts.matching(identifier: AID.Detail.descriptionTitle)
            .matching(NSPredicate(format: "value CONTAINS %@", subject)).firstMatch
        XCTAssertTrue(text.waitForExistence(timeout: 10), "Description for \(subject) did not load")
    }
}
