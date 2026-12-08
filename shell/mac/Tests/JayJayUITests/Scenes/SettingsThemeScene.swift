import XCTest

final class SettingsThemeScene: SceneBase {
    override class var startsWithDefaultSettings: Bool {
        false
    }

    override class var additionalLaunchArguments: [String] {
        [
            "-jayjay.autoExpandDescription", "NO",
            "-jayjay.hideReviewedFiles", "NO",
            "-jayjay.sideBySideDiff", "NO",
            "-jayjay.showAllFileDiffs", "NO",
            "-jayjay.appearanceMode", "dark",
            "-jayjay.tintWindowWithWallpaper", "NO"
        ]
    }

    func testDarkThemeRecolorsOpenDiffAndPersistsAcrossRelaunch() throws {
        let app = try XCTUnwrap(app)
        let second = fileRows(of: app).matching(identifier: AID.FileList.row("wip2.txt")).firstMatch
        XCTAssertTrue(second.waitForExistence(timeout: 10), "wip2.txt row missing")
        second.click()
        XCTAssertTrue(second.isSelected)

        let diffText = app.descendants(matching: .any)[AID.Diff.text].firstMatch
        XCTAssertTrue(diffText.waitForExistence(timeout: 5), "Diff text did not appear")
        let beforeDiff = diffText.screenshot().pngRepresentation

        keyStroke(",", modifiers: .command)
        selectSettingsPage("about", in: app)
        selectSettingsPage("appearance", in: app)
        let settings = settingsWindow(in: app)
        let themeList = settings.descendants(matching: .any)[AID.Settings.themeList].firstMatch
        XCTAssertTrue(themeList.waitForExistence(timeout: 5), "Theme list missing")
        XCTAssertTrue(
            settings.descendants(matching: .any)[AID.Settings.preview].firstMatch.exists,
            "Theme preview missing"
        )
        let defaultDarkRow = themeList.descendants(matching: .any)[AID.Settings.themeRow("jayjay-dark")].firstMatch
        XCTAssertTrue(defaultDarkRow.exists, "Default Dark row missing")
        XCTAssertTrue(defaultDarkRow.isSelected, "Default Dark should start selected")

        let tokyoNightRow = themeList.descendants(matching: .any)[AID.Settings.themeRow("tokyo-night")].firstMatch
        XCTAssertTrue(waitForHittable(tokyoNightRow, isHittable: true), "Tokyo Night tile is not reachable")
        tokyoNightRow.click()
        XCTAssertTrue(tokyoNightRow.isSelected, "Tokyo Night should be selected after the click")
        keyStroke(.leftArrow)
        let draculaRow = themeList.descendants(matching: .any)[AID.Settings.themeRow("dracula")].firstMatch
        XCTAssertTrue(draculaRow.wait(for: \.isSelected, toEqual: true, timeout: 5), "Left arrow should select the previous theme")
        keyStroke(.rightArrow)
        XCTAssertTrue(tokyoNightRow.wait(for: \.isSelected, toEqual: true, timeout: 5), "Right arrow should select the next theme")
        keyStroke(.upArrow)
        let nordRow = themeList.descendants(matching: .any)[AID.Settings.themeRow("nord")].firstMatch
        XCTAssertTrue(nordRow.wait(for: \.isSelected, toEqual: true, timeout: 5), "Up arrow should select the theme above")
        keyStroke(.downArrow)
        XCTAssertTrue(tokyoNightRow.wait(for: \.isSelected, toEqual: true, timeout: 5), "Down arrow should select the theme below")
        XCTAssertFalse(defaultDarkRow.isSelected, "Default Dark should no longer be selected")

        keyStroke("w", modifiers: .command)
        XCTAssertTrue(settings.waitForNonExistence(timeout: 5))

        XCTAssertTrue(second.isSelected, "File selection should remain after changing theme")
        let afterDiff = diffText.screenshot().pngRepresentation
        XCTAssertNotEqual(afterDiff, beforeDiff, "Open diff should recolor when the active dark theme changes")

        app.terminate()
        app.launch()
        XCTAssertTrue(app.windows.firstMatch.waitForExistence(timeout: 10))

        keyStroke(",", modifiers: .command)
        selectSettingsPage("appearance", in: app)
        let relaunchedList = settingsWindow(in: app).descendants(matching: .any)[AID.Settings.themeList].firstMatch
        XCTAssertTrue(relaunchedList.waitForExistence(timeout: 5), "Theme list missing after relaunch")
        let relaunchedTheme = relaunchedList.descendants(matching: .any)[AID.Settings.themeRow("tokyo-night")].firstMatch
        XCTAssertTrue(waitForHittable(relaunchedTheme, isHittable: true), "Selected theme should be visible after relaunch")
        XCTAssertTrue(relaunchedTheme.isSelected, "Tokyo Night should stay selected after relaunch")
        XCTAssertFalse(
            relaunchedList.descendants(matching: .any)[AID.Settings.themeRow("jayjay-dark")].firstMatch.isSelected,
            "Default Dark should not be selected after relaunch"
        )
    }
}
