import XCTest

final class SettingsSearchScene: SceneBase {
    func testSearchOpensThePageAndRevealsTheSetting() throws {
        let app = try XCTUnwrap(app)
        keyStroke(",", modifiers: .command)
        selectSettingsPage("appearance", in: app)
        let settings = settingsWindow(in: app)
        let wallpaperTint = settings.descendants(matching: .any)[AID.Settings.wallpaperTint].firstMatch
        XCTAssertTrue(wallpaperTint.waitForExistence(timeout: 5), "Wallpaper tint toggle missing")
        XCTAssertFalse(wallpaperTint.isHittable, "Wallpaper tint should start below the fold")
        selectSettingsPage("about", in: app)

        let field = settings.searchFields[AID.Settings.search].firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5), "Settings search field missing")
        focus(field)
        paste("wallpaper")
        keyStroke(.return)
        XCTAssertTrue(waitForHittable(wallpaperTint, isHittable: true), "Return should reveal the top result")
        capture(settings, name: "settings-search-reveal")

        focus(field)
        keyStroke("a", modifiers: .command)
        paste("font")
        let result = settings.descendants(matching: .any)[AID.Settings.searchResult("ligatures")].firstMatch
        XCTAssertTrue(result.waitForExistence(timeout: 5), "Ligatures result missing")
        capture(settings, name: "settings-search-results")
        result.click()
        let ligatures = settings.descendants(matching: .any)[AID.Settings.codeLigatures].firstMatch
        XCTAssertTrue(waitForHittable(ligatures, isHittable: true), "Clicking a result should open its page")

        focus(field)
        keyStroke("a", modifiers: .command)
        paste("e")
        keyStroke(.upArrow)
        let last = settings.descendants(matching: .any)[AID.Settings.searchResult("checkUpdates")].firstMatch
        XCTAssertTrue(waitForHittable(last, isHittable: true), "Up should scroll the list to the last result")
    }
}
