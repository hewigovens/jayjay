import XCTest

final class FileTreeScene: SceneBase {
    private static let pressesPastTheLastRow = 25

    override class var fixtureName: String {
        "file-selection-scroll"
    }

    override class var additionalLaunchArguments: [String] {
        ["-jayjay.treeFileList", "YES"]
    }

    func testFolderMenuMarksAndUnmarksItsFiles() throws {
        let app = try XCTUnwrap(app)
        let folder = app.buttons["config/environments"]
        let development = app.buttons[AID.FileList.review("config/environments/development.json")]
        let staging = app.buttons[AID.FileList.review("config/environments/staging.json")]
        XCTAssertTrue(development.waitForExistence(timeout: 10))
        development.click()
        XCTAssertTrue(development.wait(for: \.label, toEqual: "Reviewed", timeout: 5))

        folder.rightClick()
        app.menuItems["Mark 2 Files as Reviewed"].click()
        XCTAssertTrue(staging.wait(for: \.label, toEqual: "Reviewed", timeout: 5))
        XCTAssertEqual(development.label, "Reviewed")

        folder.rightClick()
        app.menuItems["Mark 2 Files as Unreviewed"].click()
        XCTAssertTrue(staging.wait(for: \.label, toEqual: "Unreviewed", timeout: 5))
        XCTAssertEqual(development.label, "Unreviewed")
    }

    func testTreeNavigationFollowsVisibleRowsAndSkipsCollapsedFolders() throws {
        let app = try XCTUnwrap(app)
        let first = fileRows(of: app).matching(identifier: AID.FileList.row("assets/logo.bin")).firstMatch
        let rootRow = fileRows(of: app).matching(identifier: AID.FileList.row("a-root.txt")).firstMatch
        let config = fileRows(of: app).matching(identifier: AID.FileList.row("config/environments/development.json")).firstMatch
        let guide = fileRows(of: app).matching(identifier: AID.FileList.row("docs/guides/guide-01.md")).firstMatch
        XCTAssertTrue(first.waitForExistence(timeout: 10))
        XCTAssertTrue(first.wait(for: \.isSelected, toEqual: true, timeout: 5))
        first.click()
        keyStroke("k")
        XCTAssertTrue(first.wait(for: \.isSelected, toEqual: true, timeout: 5))
        keyStroke("j")
        XCTAssertTrue(config.wait(for: \.isSelected, toEqual: true, timeout: 5))
        app.buttons["config/environments"].click()
        first.click()
        keyStroke("j")
        XCTAssertTrue(guide.wait(for: \.isSelected, toEqual: true, timeout: 5))
        keyStroke(.space)
        let nextGuide = fileRows(of: app).matching(identifier: AID.FileList.row("docs/guides/guide-02.md")).firstMatch
        XCTAssertTrue(nextGuide.wait(for: \.isSelected, toEqual: true, timeout: 5))
        for _ in 0 ..< Self.pressesPastTheLastRow {
            keyStroke("j")
        }
        XCTAssertTrue(rootRow.wait(for: \.isSelected, toEqual: true, timeout: 5))
        XCTAssertTrue(waitForHittable(rootRow, isHittable: true))
        keyStroke("k")
        let lastFolderFile = fileRows(of: app).matching(identifier: AID.FileList.row("src/modules/module-08.swift")).firstMatch
        XCTAssertTrue(lastFolderFile.wait(for: \.isSelected, toEqual: true, timeout: 5))
        XCTAssertTrue(waitForHittable(lastFolderFile, isHittable: true))
    }

    func testCollapsingASelectedFolderKeepsItsDiffsInThePreview() throws {
        let app = try XCTUnwrap(app)
        let development = "config/environments/development.json"
        let staging = "config/environments/staging.json"
        let first = fileRows(of: app).matching(identifier: AID.FileList.row(development)).firstMatch
        let second = fileRows(of: app).matching(identifier: AID.FileList.row(staging)).firstMatch
        XCTAssertTrue(first.waitForExistence(timeout: 10))
        first.click()
        XCUIElement.perform(withKeyModifiers: .command) { second.click() }
        XCTAssertTrue(first.isSelected)
        XCTAssertTrue(second.isSelected)
        app.buttons["config/environments"].click()
        XCTAssertTrue(first.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.buttons[AID.FileEditor.open(development)].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons[AID.FileEditor.open(staging)].waitForExistence(timeout: 5))
    }

    func testSpaceRevealsNextUnreviewedFileInCollapsedFolder() throws {
        let app = try XCTUnwrap(app)
        let development = fileRows(of: app).matching(identifier: AID.FileList.row("config/environments/development.json")).firstMatch
        let staging = fileRows(of: app).matching(identifier: AID.FileList.row("config/environments/staging.json")).firstMatch
        let feature = fileRows(of: app).matching(identifier: AID.FileList.row("src/features/area-01/component.swift")).firstMatch
        XCTAssertTrue(development.waitForExistence(timeout: 10))
        app.buttons[AID.FileList.filterToggle].click()
        XCTAssertTrue(app.element(AID.FileList.filterField).waitForExistence(timeout: 5))
        paste("ent")
        keyStroke(.return)
        XCTAssertTrue(development.wait(for: \.isSelected, toEqual: true, timeout: 5))
        app.buttons["src/features"].click()
        XCTAssertTrue(feature.waitForNonExistence(timeout: 5))

        keyStroke(.space)
        XCTAssertTrue(staging.wait(for: \.isSelected, toEqual: true, timeout: 5))
        keyStroke(.space)
        XCTAssertTrue(feature.wait(for: \.isSelected, toEqual: true, timeout: 5))
        XCTAssertTrue(waitForHittable(feature, isHittable: true))
    }
}
