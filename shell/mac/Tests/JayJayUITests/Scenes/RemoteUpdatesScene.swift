import XCTest

/// In the `remote-updates` fixture `main` moved on the remote after it was pushed.
final class RemoteUpdatesScene: SceneBase {
    override class var fixtureName: String {
        "remote-updates"
    }

    override class var additionalLaunchArguments: [String] {
        ["-jayjay.checksRemoteUpdates", "YES"]
    }

    func testPullIsMarkedUntilTheRemoteChangeIsFetched() throws {
        let app = try XCTUnwrap(app)
        let pull = app.buttons[AID.Toolbar.pull]
        XCTAssertTrue(pull.waitForExistence(timeout: 10), "Pull toolbar button missing")
        XCTAssertTrue(
            wait(for: pull, valueContaining: "Changed on the remote: main@origin"),
            "Pull does not report the remote change: \(String(describing: pull.value))"
        )
        capture(app.windows.firstMatch, name: "remote-updates-marked")

        pull.click()

        XCTAssertTrue(
            wait(for: pull, valueContaining: "Last fetched"),
            "Pull does not report the fetch: \(String(describing: pull.value))"
        )
        XCTAssertFalse((pull.value as? String ?? "").contains("Changed on the remote"), "Pull stayed marked after fetching")
        capture(app.windows.firstMatch, name: "remote-updates-fetched")

        keyStroke(",", modifiers: [.command])
        selectSettingsPage("workflow", in: app)
        let checksRemotes = settingsWindow(in: app).switches[AID.Settings.checkRemoteUpdates]
        XCTAssertTrue(checksRemotes.waitForExistence(timeout: 5))
        XCTAssertEqual(checksRemotes.value as? Int, 1)
        capture(settingsWindow(in: app), name: "remote-updates-setting")
    }

    private func wait(for element: XCUIElement, valueContaining text: String) -> Bool {
        let expectation = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value CONTAINS %@", text), object: element)
        return XCTWaiter.wait(for: [expectation], timeout: 10) == .completed
    }
}
