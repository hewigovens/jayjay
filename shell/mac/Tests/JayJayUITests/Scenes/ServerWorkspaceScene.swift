import XCTest

final class ServerWorkspaceScene: SceneBase {
    override class var fixtureName: String {
        "two"
    }

    override class var additionalLaunchArguments: [String] {
        ["-jayjay.hasCompletedOnboarding", "YES", "-jayjay.sendsAnonymousStats", "NO", "-SUEnableAutomaticChecks", "NO"]
    }

    private static let aliasConfig = FileManager.default.temporaryDirectory.appendingPathComponent("server-aliases-\(UUID().uuidString).toml")

    override class var launchEnvironment: [String: String] {
        ["JJ_CONFIG": aliasConfig.path]
    }

    override func setUpWithError() throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["JAYJAY_TEST_SERVER_SCENE"] == "1", "Requires the live JJ Server fixture")
        let aliases = """
        [revset-aliases]
        tip = "greeting"
        "chosen(x)" = "latest(ancestors(x))"
        """
        try aliases.write(to: Self.aliasConfig, atomically: true, encoding: .utf8)
        addTeardownBlock { try? FileManager.default.removeItem(at: Self.aliasConfig) }
        try super.setUpWithError()
    }

    func testConfiguredAliasesFilterTheGraph() throws {
        let app = try XCTUnwrap(app)
        let rows = try waitForDAGRows()
        XCTAssertGreaterThan(rows.count, 1)
        XCTAssertTrue(app.staticTexts["Read-only JJ Server workspace"].exists)
        let bar = app.buttons[AID.Toolbar.revsetBar]
        bar.click()
        let field = app.element(AID.Toolbar.revsetField).firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        keyStroke("a", modifiers: [.command])
        paste("chosen(tip)")
        keyStroke(.return)
        XCTAssertTrue(bar.waitForExistence(timeout: 5))
        XCTAssertEqual(bar.value as? String, "chosen(tip)")
        let oneChange = NSPredicate { _, _ in rows.count == 1 }
        expectation(for: oneChange, evaluatedWith: nil)
        waitForExpectations(timeout: 10)
        XCTAssertFalse(rows.firstMatch.identifier.hasPrefix("dag.row.zzzzzzzz"))
        let pull = app.buttons[AID.Toolbar.pull]
        let push = app.buttons[AID.Toolbar.push]
        XCTAssertTrue(pull.isEnabled)
        XCTAssertTrue(push.exists)
        XCTAssertFalse(push.isEnabled)
        try "[revset-aliases]\ntip = 'root()'\n'chosen(x)' = 'latest(ancestors(x))'".write(to: Self.aliasConfig, atomically: true, encoding: .utf8)
        pull.click()
        expectation(for: NSPredicate { _, _ in
            rows.count == 1 && rows.firstMatch.identifier.hasPrefix("dag.row.zzzzzzzz")
        }, evaluatedWith: nil)
        waitForExpectations(timeout: 10)
        let proof = XCTAttachment(screenshot: app.windows.firstMatch.screenshot())
        proof.name = "JJ Server configured aliases"
        proof.lifetime = .keepAlways
        add(proof)
    }

    func testUnavailableActionExplainsReadOnlyWorkspace() throws {
        let app = try XCTUnwrap(app)
        _ = try waitForDAGRows()
        app.menuBars.menuBarItems["Repository"].click()
        let action = app.menuItems["Clean Up Stale Bookmarks"]
        XCTAssertTrue(action.waitForExistence(timeout: 5))
        action.click()
        let message = app.staticTexts["This action is unavailable in a read-only JJ Server workspace. Open a local jj workspace to use it."]
        XCTAssertTrue(message.waitForExistence(timeout: 5))
        let proof = XCTAttachment(screenshot: app.windows.firstMatch.screenshot())
        proof.name = "JJ Server read-only alert"
        proof.lifetime = .keepAlways
        add(proof)
    }

    func testBrowseChangeAndRefresh() throws {
        let app = try XCTUnwrap(app)
        let rows = dagRows(of: app)
        XCTAssertTrue(rows.firstMatch.waitForExistence(timeout: 10))
        let file = app.element(AID.FileList.row("greeting.txt"))
        for row in rows.allElementsBoundByIndex {
            row.click()
            if file.waitForExistence(timeout: 1) { break }
        }
        clickCenter(file, timeout: 5, message: "Missing changed file")
        let diff = app.textViews[AID.Diff.text].firstMatch
        let containsGreeting = NSPredicate(format: "value CONTAINS %@", "Read-only browser fixture")
        expectation(for: containsGreeting, evaluatedWith: diff)
        waitForExpectations(timeout: 10)
        app.typeKey("r", modifierFlags: .command)
        XCTAssertTrue(file.waitForExistence(timeout: 10))
        XCTAssertTrue(containsGreeting.evaluate(with: diff))
        let proof = XCTAttachment(screenshot: app.windows.firstMatch.screenshot())
        proof.name = "JJ Server native repository window"
        proof.lifetime = .keepAlways
        add(proof)
    }
}
