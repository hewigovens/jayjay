import XCTest

final class WorkspaceRecoveryScene: SceneBase {
    override class var fixtureName: String {
        "workspace-recovery"
    }

    func testInspectRecoveredEditsOutsideTheActiveRevset() throws {
        let app = try XCTUnwrap(app)
        let source = app.windows[Self.fixtureName]
        let chip = dagRows(of: app).matching(NSPredicate(format: "value CONTAINS %@", "agent@ is stale")).firstMatch
        XCTAssertTrue(chip.waitForExistence(timeout: 10))
        capture(source, name: "Stale sibling")

        openWorkspaceTitlePicker(in: source)
        app.buttons[AID.Picker.overview].click()
        let warning = app.descendants(matching: .any).matching(NSPredicate(
            format: "label CONTAINS %@ OR value CONTAINS %@", "Stale workspace: agent", "Stale workspace: agent"
        )).firstMatch
        XCTAssertTrue(warning.waitForExistence(timeout: 10))
        capture(app.windows.firstMatch, name: "Stale overview lane")
        keyStroke("w", modifiers: [.command])

        openWorkspaceTitlePicker(in: source)
        app.buttons[AID.Picker.row("ws-agent")].click()
        let agent = app.windows["workspace-recovery-agent"]
        XCTAssertTrue(agent.waitForExistence(timeout: 10))
        let stale = dagRows(of: app).matching(NSPredicate(format: "value CONTAINS %@", "Working copy is stale")).firstMatch
        XCTAssertTrue(stale.waitForExistence(timeout: 5))
        let bar = app.buttons[AID.Toolbar.revsetBar]
        bar.click()
        keyStroke("a", modifiers: [.command])
        paste("none()")
        keyStroke(.return)
        let empty = NSPredicate(format: "value == %@", "none()")
        expectation(for: empty, evaluatedWith: bar)
        waitForExpectations(timeout: 5)
        keyStroke("r", modifiers: [.command])
        let versions = app.buttons[AID.Sidebar.showVersions]
        XCTAssertTrue(versions.waitForExistence(timeout: 10))
        XCTAssertEqual(bar.value as? String, "none()")
        capture(agent, name: "Recovery outside the filter")
        versions.click()
        XCTAssertTrue(app.buttons[AID.Sidebar.divergentCount].waitForExistence(timeout: 5))
        XCTAssertTrue(versions.waitForNonExistence(timeout: 5))
        XCTAssertEqual(dagRows(of: app).count, 2)
        capture(agent, name: "Recovered versions")
    }
}
