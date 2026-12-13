import XCTest

final class SyntaxAwareDiffScene: SceneBase {
    override class var fixtureName: String {
        "syntax-aware"
    }

    override class var additionalLaunchArguments: [String] {
        ["-jayjay.treeFileList", "NO", "-jayjay.syntaxAwareDiff", "NO"]
    }

    func testToggleUpdatesOpenDiffAndKeepsSelection() throws {
        let app = try XCTUnwrap(app)
        let file = fileRows(of: app).matching(identifier: AID.FileList.row("service.swift")).firstMatch
        XCTAssertTrue(file.waitForExistence(timeout: 10))
        file.click()
        let text = app.textViews[AID.Diff.text].firstMatch
        XCTAssertTrue(text.waitForExistence(timeout: 10))
        let source = try XCTUnwrap(text.value as? String)
        XCTAssertTrue(source.contains("9090"))
        let word = text.screenshot().pngRepresentation
        capture(text, name: "word")

        func toggle(enabled: Bool) {
            keyStroke(",", modifiers: .command)
            selectSettingsPage("diff", in: app)
            let settings = settingsWindow(in: app)
            let control = settings.switches[AID.Settings.syntaxAwareDiff]
            XCTAssertTrue(control.waitForExistence(timeout: 5))
            XCTAssertEqual(control.value as? Int, enabled ? 0 : 1)
            control.click()
            XCTAssertEqual(control.value as? Int, enabled ? 1 : 0)
            if enabled {
                capture(settings, name: "syntax-aware-setting")
            }
            keyStroke("w", modifiers: .command)
            XCTAssertTrue(settings.waitForNonExistence(timeout: 5))
            XCTAssertTrue(file.isSelected)
            XCTAssertTrue(text.waitForExistence(timeout: 5))
            XCTAssertEqual(text.value as? String, source)
        }

        toggle(enabled: true)
        let syntax = text.screenshot().pngRepresentation
        capture(text, name: "syntax")
        XCTAssertNotEqual(syntax, word)
        toggle(enabled: false)
        XCTAssertEqual(text.screenshot().pngRepresentation, word)
    }
}
