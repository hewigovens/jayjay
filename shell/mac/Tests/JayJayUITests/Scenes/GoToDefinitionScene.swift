import XCTest

final class GoToDefinitionScene: SceneBase {
    override class var fixtureName: String {
        "go-to-definition"
    }

    /// An Operation Log left open by an earlier scene narrows the side-by-side panes until the names wrap.
    override class var additionalLaunchArguments: [String] {
        ["-jayjay.showsOperationLog", "NO"]
    }

    func testCommandClickJumpsInsideTheDiffAndListsDefinitionsOutsideIt() throws {
        let app = try XCTUnwrap(app)
        _ = try waitForDAGRows()
        clickCenter(app.descendants(matching: .any)[AID.FileList.row("main.rs")].firstMatch, message: "main.rs row missing")

        let diff = app.textViews[AID.Diff.text].firstMatch
        XCTAssertTrue(waitForDiff(diff, containing: "added_helper();"), "The call never appeared")
        XCUIElement.perform(withKeyModifiers: .command) {
            word(onLine: 1, of: diff).hover()
            capture(app.windows.firstMatch, name: "hover")
        }

        commandClick(line: 1, in: diff)
        XCTAssertTrue(waitForDiff(diff, containing: "pub fn added_helper"), "⌘-click did not open the file that defines the call")
        let back = app.buttons[AID.Diff.symbolBack].firstMatch
        XCTAssertTrue(back.waitForExistence(timeout: 5), "No way back to the call")
        capture(app.windows.firstMatch, name: "jumped")
        app.typeKey("[", modifierFlags: .command)
        XCTAssertTrue(waitForDiff(diff, containing: "added_helper();"), "⌘[ did not return to the call")
        XCTAssertFalse(back.exists, "Back stayed after returning")

        commandClick(line: 3, in: diff)
        XCTAssertTrue(waitForDiff(diff, containing: "pub fn folded_helper"), "The jump did not unfold the lines that hide the definition")
        clickCenter(back, message: "No way back from the unfolded definition")
        XCTAssertTrue(waitForDiff(diff, containing: "added_helper();"), "Back did not return to the call")

        commandClick(line: 2, in: diff)
        let definition = app.descendants(matching: .any)[AID.Diff.symbolRow(path: "shared.rs", line: 1)].firstMatch
        XCTAssertTrue(definition.waitForExistence(timeout: 5), "The panel does not list a definition outside the diff")
        let preview = app.textViews[AID.Diff.symbolPreview].firstMatch
        XCTAssertTrue(waitForDiff(preview, containing: "count * 2"), "The panel does not preview the file")
        XCTAssertFalse(app.buttons[AID.Diff.symbolShowInDiff].exists, "A file outside the diff cannot be shown in it")
        capture(app.descendants(matching: .any)[AID.Diff.symbolPanel].firstMatch, name: "panel")

        app.typeKey(.downArrow, modifierFlags: [])
        app.typeKey(.downArrow, modifierFlags: [])
        XCTAssertTrue(app.buttons[AID.Diff.symbolShowInDiff].waitForExistence(timeout: 3), "↓ did not select the use in the diff")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(definition.waitForNonExistence(timeout: 3), "Escape left the panel open")

        clickCenter(app.buttons[AID.Diff.layoutToggle].firstMatch, message: "Layout toggle missing")
        let newSide = app.textViews.matching(identifier: AID.Diff.sideBySide).element(boundBy: 1)
        XCTAssertTrue(waitForDiff(newSide, containing: "added_helper();"), "Side-by-side never appeared")
        commandClick(line: 0, in: newSide)
        XCTAssertTrue(waitForDiff(diff, containing: "pub fn added_helper"), "⌘-click did nothing in side-by-side")
        clickCenter(back, message: "No way back to side-by-side")
        XCTAssertTrue(waitForDiff(newSide, containing: "added_helper();"), "Back did not return to side-by-side")
        clickCenter(app.buttons[AID.Diff.layoutToggle].firstMatch, message: "Layout toggle missing")

        clickCenter(app.descendants(matching: .any)[AID.Diff.showAllFiles].firstMatch, message: "Show all files missing")
        let stacked = app.textViews.matching(identifier: AID.Diff.text)
        let call = stacked.element(boundBy: 1)
        XCTAssertTrue(waitForDiff(call, containing: "added_helper();"), "The stack does not show both files")
        commandClick(line: 1, in: call)
        XCTAssertTrue(back.waitForExistence(timeout: 5), "⌘-click did nothing in the stack")
        XCTAssertEqual(stacked.count, 2, "A jump inside the stack left it")
        capture(app.windows.firstMatch, name: "stacked")
    }

    func testMenuAndPaletteGoToTheDefinitionOfTheClickedName() throws {
        let app = try XCTUnwrap(app)
        _ = try waitForDAGRows()
        clickCenter(app.descendants(matching: .any)[AID.FileList.row("main.rs")].firstMatch, message: "main.rs row missing")
        let diff = app.textViews[AID.Diff.text].firstMatch
        XCTAssertTrue(waitForDiff(diff, containing: "added_helper();"), "The call never appeared")

        let menuItem = openEditMenu(app)
        XCTAssertFalse(menuItem.isEnabled, "Go to Definition is offered before a name is clicked")
        app.typeKey(.escape, modifierFlags: [])

        word(onLine: 1, of: diff).click()
        XCTAssertTrue(openEditMenu(app).isEnabled, "Clicking a name did not enable Go to Definition")
        capture(app.windows.firstMatch, name: "menu")
        menuItem.click()
        XCTAssertTrue(waitForDiff(diff, containing: "pub fn added_helper"), "The menu did not open the file that defines the call")
        capture(app.windows.firstMatch, name: "jump-selection")

        clickCenter(app.buttons[AID.Diff.symbolBack].firstMatch, message: "No way back to the call")
        XCTAssertTrue(waitForDiff(diff, containing: "added_helper();"), "Back did not return to the call")
        word(onLine: 3, of: diff).rightClick()
        let contextItem = diff.menuItems["Go to Definition"].firstMatch
        XCTAssertTrue(contextItem.waitForExistence(timeout: 3), "The context menu does not offer Go to Definition")
        capture(app.windows.firstMatch, name: "context-menu")
        contextItem.click()
        XCTAssertTrue(waitForDiff(diff, containing: "pub fn folded_helper"), "The context menu did not go to the definition")
        clickCenter(app.buttons[AID.Diff.symbolBack].firstMatch, message: "No way back to the call")
        XCTAssertTrue(waitForDiff(diff, containing: "added_helper();"), "Back did not return to the call")

        word(onLine: 2, of: diff).doubleClick()
        keyStroke("p", modifiers: [.command, .shift])
        let field = app.textFields[AID.Palette.textField]
        XCTAssertTrue(field.waitForExistence(timeout: 5), "Command palette missing")
        field.click()
        paste("Go to Definition")
        let command = app.element(AID.Palette.item("Go to Definition"))
        XCTAssertTrue(command.waitForExistence(timeout: 5), "The palette does not list Go to Definition")
        capture(command, name: "palette")
        command.click()
        let definition = app.descendants(matching: .any)[AID.Diff.symbolRow(path: "shared.rs", line: 1)].firstMatch
        XCTAssertTrue(definition.waitForExistence(timeout: 5), "The palette did not find the selected name")
        let panel = app.descendants(matching: .any)[AID.Diff.symbolPanel].firstMatch
        capture(panel, name: "palette-result")
        app.typeKey(.downArrow, modifierFlags: [])
        capture(panel, name: "long-line")
    }

    func testJumpsFromTheStackToFilesItCannotShow() throws {
        let app = try XCTUnwrap(app)
        _ = try waitForDAGRows()
        clickCenter(app.descendants(matching: .any)[AID.Diff.showAllFiles].firstMatch, message: "Show all files missing")
        let stacked = app.textViews.matching(identifier: AID.Diff.text)
        let call = stacked.element(boundBy: 1)
        XCTAssertTrue(waitForDiff(call, containing: "large_helper();"), "The stack does not show main.rs")

        commandClick(line: 5, in: call)
        let diff = stacked.firstMatch
        XCTAssertTrue(waitForDiff(diff, containing: "pub fn large_helper"), "The jump did not open the large file")
        capture(app.windows.firstMatch, name: "large")
        let back = app.buttons[AID.Diff.symbolBack].firstMatch
        clickCenter(back, message: "Opening the large file alone lost the way back")
        XCTAssertTrue(waitForDiff(call, containing: "large_helper();"), "Back did not return to the stack")

        commandClick(line: 4, in: call)
        let definition = app.descendants(matching: .any)[AID.Diff.symbolRow(path: "renamed.rs", line: 1)].firstMatch
        XCTAssertTrue(definition.waitForExistence(timeout: 5), "A renamed file without changes was not previewed")
        XCTAssertFalse(app.buttons[AID.Diff.symbolShowInDiff].exists, "A renamed file has no diff to show")
    }

    func testARewrittenChangeForgetsWhereTheJumpStarted() throws {
        let app = try XCTUnwrap(app)
        _ = try waitForDAGRows()
        clickCenter(app.descendants(matching: .any)[AID.FileList.row("main.rs")].firstMatch, message: "main.rs row missing")
        let diff = app.textViews[AID.Diff.text].firstMatch
        XCTAssertTrue(waitForDiff(diff, containing: "added_helper();"), "The call never appeared")
        commandClick(line: 1, in: diff)
        let back = app.buttons[AID.Diff.symbolBack].firstMatch
        XCTAssertTrue(back.waitForExistence(timeout: 5), "No way back to the call")

        // The runner is sandboxed away from the fixture, so the app makes the edit, on an added line to leave the other tests' unchanged lines alone.
        app.textViews[AID.Diff.gutter].firstMatch.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 12, dy: 83)).rightClick()
        let edit = app.menuItems.matching(NSPredicate(format: "title BEGINSWITH 'Edit File at Line '")).firstMatch
        XCTAssertTrue(edit.waitForExistence(timeout: 5), "The gutter does not offer to edit the file")
        edit.click()
        let editor = app.textViews[AID.FileEditor.content]
        XCTAssertTrue(editor.waitForExistence(timeout: 60), "File editor did not appear")
        paste("// ")
        app.buttons[AID.FileEditor.save].click()
        XCTAssertTrue(editor.waitForNonExistence(timeout: 10), "Editor did not close after saving")
        XCTAssertTrue(back.waitForNonExistence(timeout: 15), "Back still points at the lines before the rewrite")
        XCTAssertTrue(waitForDiff(diff, containing: "pub fn added_helper"), "The rewrite left the definition")
    }

    func testOlderChangeOpensOnlyFilesTheWorkingCopyLeftAloneInTheEditor() throws {
        let app = try XCTUnwrap(app)
        try waitForDAGRows().element(boundBy: 1).click()
        let diff = app.textViews[AID.Diff.text].firstMatch
        let panel = app.descendants(matching: .any)[AID.Diff.symbolPanel].firstMatch
        let preview = app.textViews[AID.Diff.symbolPreview].firstMatch
        for (path, name, opens) in [("shared.rs", "shared_total", true), ("helper.rs", "folded_helper", false)] {
            clickCenter(app.descendants(matching: .any)[AID.FileList.row(path)].firstMatch, message: "\(path) row missing")
            XCTAssertTrue(waitForDiff(diff, containing: "pub fn \(name)"), "\(path) never appeared")
            XCUIElement.perform(withKeyModifiers: .command) {
                word(onLine: 0, of: diff).withOffset(CGVector(dx: 50, dy: 0)).click()
            }
            XCTAssertTrue(waitForDiff(preview, containing: name), "The panel does not preview \(path)")
            capture(panel, name: "older-\(name)")
            XCTAssertEqual(app.buttons[AID.Diff.symbolOpenInEditor].exists, opens, path)
            app.typeKey(.escape, modifierFlags: [])
            XCTAssertTrue(panel.waitForNonExistence(timeout: 3), "Escape left the panel open")
        }
    }

    func testContextMenuFindsTheClickedWord() throws {
        let app = try XCTUnwrap(app)
        _ = try waitForDAGRows()
        clickCenter(app.descendants(matching: .any)[AID.FileList.row("main.rs")].firstMatch, message: "main.rs row missing")
        let diff = app.textViews[AID.Diff.text].firstMatch
        XCTAssertTrue(waitForDiff(diff, containing: "added_helper();"), "The call never appeared")

        word(onLine: 1, of: diff).rightClick()
        XCTAssertTrue(diff.menuItems["Find…"].firstMatch.waitForExistence(timeout: 3), "The context menu does not offer Find")
        app.typeKey(.escape, modifierFlags: [])
        find(word: "shared_total", onLine: 2, of: diff, in: app)
        app.typeText("helper")
        capture(app.windows.firstMatch, name: "find-typed")
        app.typeKey(.return, modifierFlags: [])
        capture(app.windows.firstMatch, name: "find-next")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(app.searchFields.matching(NSPredicate(format: "value == 'helper'")).firstMatch.waitForNonExistence(timeout: 3), "Escape left the find bar open")

        clickCenter(app.descendants(matching: .any)[AID.Diff.showAllFiles].firstMatch, message: "Show all files missing")
        let call = app.textViews.matching(identifier: AID.Diff.text).element(boundBy: 1)
        XCTAssertTrue(waitForDiff(call, containing: "added_helper();"), "The stack does not show both files")
        find(word: "added_helper", onLine: 1, of: call, in: app)
    }

    private func find(word name: String, onLine line: Int, of diff: XCUIElement, in app: XCUIApplication) {
        word(onLine: line, of: diff).rightClick()
        let items = diff.menuItems.matching(NSPredicate(format: "title == 'Find…'"))
        XCTAssertTrue(items.firstMatch.waitForExistence(timeout: 3), "The context menu does not offer Find")
        XCTAssertEqual(items.count, 1)
        items.firstMatch.click()
        let field = app.searchFields.matching(NSPredicate(format: "value == %@", name)).firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5), "Find does not search for \(name)")
        capture(app.windows.firstMatch, name: "find-\(name)")
    }

    private func openEditMenu(_ app: XCUIApplication) -> XCUIElement {
        app.menuBars.menuBarItems["Edit"].click()
        let item = app.menuBars.menuItems["Go to Definition"].firstMatch
        XCTAssertTrue(item.waitForExistence(timeout: 3), "Go to Definition is not in the Edit menu")
        return item
    }

    private func waitForDiff(_ text: XCUIElement, containing expected: String) -> Bool {
        let shown = NSPredicate { _, _ in text.exists && (text.value as? String ?? "").contains(expected) }
        return XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: shown, object: nil)], timeout: 10) == .completed
    }

    /// A few characters into the first word.
    private func word(onLine line: Int, of text: XCUIElement) -> XCUICoordinate {
        text.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 40, dy: 8 + CGFloat(line) * 15))
    }

    private func commandClick(line: Int, in text: XCUIElement) {
        XCUIElement.perform(withKeyModifiers: .command) { word(onLine: line, of: text).click() }
    }
}
