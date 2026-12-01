import XCTest

final class MoveToChangeScene: SceneBase {
    override class var fixtureName: String {
        "move-to-change"
    }

    func testDragFileOntoChangeRow() throws {
        let app = try XCTUnwrap(app)
        let rows = try waitForDAGRows()
        let destination = try dagRow(containing: "add feature", in: rows)
        let immutableRow = try dagRow(containing: "initial", in: rows)
        let firstFile = fileRowElement("drag-file.txt", in: app)
        let secondFile = fileRowElement("drag-file-2.txt", in: app)
        XCTAssertTrue(firstFile.waitForExistence(timeout: 10), "drag-file.txt row missing")
        XCTAssertTrue(secondFile.waitForExistence(timeout: 10), "drag-file-2.txt row missing")

        firstFile.click()
        XCUIElement.perform(withKeyModifiers: .command) { secondFile.click() }
        XCTAssertTrue(firstFile.isSelected, "drag-file.txt should be selected")
        XCTAssertTrue(secondFile.isSelected, "Command-click should add drag-file-2.txt to the selection")

        let start = firstFile.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        let end = destination.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        start.click(forDuration: 0.25, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0.25)

        XCTAssertTrue(
            firstFile.waitForNonExistence(timeout: 10),
            "drag-file.txt did not leave the working copy after multi-file drag"
        )
        XCTAssertTrue(
            secondFile.waitForNonExistence(timeout: 10),
            "drag-file-2.txt did not leave the working copy after multi-file drag"
        )
        capture(app, name: "after-file-drag")

        clickCenter(destination, message: "add feature row missing after drag")
        XCTAssertTrue(
            fileRowElement("drag-file.txt", in: app).waitForExistence(timeout: 10),
            "drag-file.txt did not appear in destination change"
        )
        XCTAssertTrue(
            fileRowElement("drag-file-2.txt", in: app).waitForExistence(timeout: 10),
            "drag-file-2.txt did not appear in destination change"
        )

        // Last on purpose: AppKit swallows clicks while a refused drag slides back.
        let movedFile = fileRowElement("drag-file.txt", in: app)
        movedFile.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).click(
            forDuration: 0.25,
            thenDragTo: immutableRow.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)),
            withVelocity: .slow,
            thenHoldForDuration: 0.25
        )

        XCTAssertTrue(movedFile.exists, "drag-file.txt should stay in its change after a refused drop")
        let immutableText = [immutableRow.label, immutableRow.value as? String].compactMap { $0 }.joined(separator: " ")
        XCTAssertFalse(
            immutableText.contains("Esc to cancel"),
            "Immutable row kept its drop hint after release: \(immutableText)"
        )
        capture(app, name: "after-refused-drop")
    }

    func testMenuAndPickerMoveFileByKeyboard() throws {
        let app = try XCTUnwrap(app)
        let rows = try waitForDAGRows()
        let fileRow = fileRowElement("menu-file.txt", in: app)
        rightClickCenter(fileRow, timeout: 10, message: "menu-file.txt row missing")

        let menuItem = app.menuItems["Move into Change…"].firstMatch
        XCTAssertTrue(menuItem.waitForExistence(timeout: 5), "\"Move into Change…\" menu item missing")
        menuItem.click()

        let searchField = app.textFields[AID.Picker.searchField].firstMatch
        XCTAssertTrue(searchField.waitForExistence(timeout: 5), "Move picker search field did not appear")
        searchField.click()
        paste("add feature")
        keyStroke(.return)

        XCTAssertTrue(
            fileRow.waitForNonExistence(timeout: 10),
            "menu-file.txt did not leave the working copy after picker move"
        )

        let destination = try dagRow(containing: "add feature", in: rows)
        clickCenter(destination, message: "add feature row missing")
        XCTAssertTrue(
            fileRowElement("menu-file.txt", in: app).waitForExistence(timeout: 10),
            "menu-file.txt did not appear in destination change"
        )
    }

    func testDragDiffEditSelectionOntoChangeRow() throws {
        let app = try XCTUnwrap(app)
        let rows = try waitForDAGRows()
        let source = try dagRow(containing: "add hello", in: rows)
        let destination = try dagRow(containing: "add feature", in: rows)

        clickCenter(source, message: "add hello row missing")
        let openDiffEdit = app.buttons[AID.DiffEdit.open].firstMatch
        XCTAssertTrue(openDiffEdit.waitForExistence(timeout: 10), "Edit Diff button missing")
        openDiffEdit.click()

        let gutter = app.textViews[AID.Diff.gutter].firstMatch
        XCTAssertTrue(gutter.waitForExistence(timeout: 10), "Diff Edit gutter missing")
        gutter.coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: 12, dy: 12))
            .click()

        let dragHandle = app.descendants(matching: .any)[AID.DiffEdit.dragHandle].firstMatch
        XCTAssertTrue(dragHandle.waitForExistence(timeout: 10), "Diff Edit drag handle did not appear")
        capture(app, name: "diff-edit-bar")

        let start = dragHandle.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        let end = destination.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        start.click(forDuration: 0.25, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0.25)

        XCTAssertTrue(
            dragHandle.waitForNonExistence(timeout: 10),
            "Diff Edit did not close after dragging selection onto change"
        )
        capture(app, name: "after-diff-edit-drag")

        clickCenter(destination, message: "add feature row missing after diff-edit drag")
        XCTAssertTrue(
            fileRowElement("hello.txt", in: app).waitForExistence(timeout: 10),
            "hello.txt did not appear in destination change after diff-edit drag"
        )
    }

    private func fileRowElement(_ path: String, in app: XCUIApplication) -> XCUIElement {
        app.descendants(matching: .any)
            .matching(NSPredicate(format: "identifier == %@", AID.FileList.row(path)))
            .firstMatch
    }

    private func dagRow(containing text: String, in rows: XCUIElementQuery) throws -> XCUIElement {
        let match = rows.matching(NSPredicate(format: "value CONTAINS %@", text)).firstMatch
        XCTAssertTrue(match.waitForExistence(timeout: 10), "DAG row containing \"\(text)\" missing")
        return match
    }
}
