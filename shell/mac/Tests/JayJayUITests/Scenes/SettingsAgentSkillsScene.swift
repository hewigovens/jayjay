import AppKit
import XCTest

final class SettingsAgentSkillsScene: SceneBase {
    override class var launchEnvironment: [String: String] {
        ["JAYJAY_SKILLS_HOME": fixtureRoot.appendingPathComponent("agent-skills-home").path]
    }

    func testInstallsAndRemovesSkillFromSettings() throws {
        let app = try XCTUnwrap(app)
        keyStroke(",", modifiers: [.command])
        selectSettingsPage("integrations", in: app)
        let window = settingsWindow(in: app)
        let toggle = window.switches[AID.Settings.agentSkill]
        XCTAssertTrue(toggle.waitForExistence(timeout: 5))
        XCTAssertTrue(toggle.wait(for: \.isEnabled, toEqual: true, timeout: 5))
        XCTAssertEqual(toggle.value as? Int, 0)
        toggle.click()
        assertSkillValue(1, toggle: toggle)
        capture(window, name: "Coding Agents - installed")

        selectSettingsPage("workflow", in: app)
        selectSettingsPage("integrations", in: app)
        XCTAssertTrue(toggle.wait(for: \.isEnabled, toEqual: true, timeout: 5))
        XCTAssertEqual(toggle.value as? Int, 1)
        toggle.click()
        assertSkillValue(0, toggle: toggle)
    }

    func testCopiesMcpSetupForAnAgent() throws {
        let app = try XCTUnwrap(app)
        NSPasteboard.general.clearContents()
        keyStroke(",", modifiers: [.command])
        selectSettingsPage("integrations", in: app)
        let window = settingsWindow(in: app)
        let copySetup = window.descendants(matching: .any)[AID.Settings.mcpCopySetup].firstMatch
        XCTAssertTrue(copySetup.waitForExistence(timeout: 5), "Copy Setup menu missing")
        copySetup.click()
        let codex = app.menuItems["Codex"]
        XCTAssertTrue(codex.waitForExistence(timeout: 5), "Codex missing from the Copy Setup menu")
        codex.click()

        let command = try XCTUnwrap(NSPasteboard.general.string(forType: .string), "nothing copied")
        XCTAssertTrue(command.hasPrefix("codex mcp add jayjay -- "), command)
        XCTAssertTrue(command.hasSuffix("/Contents/MacOS/JayJay mcp"), command)
        XCTAssertTrue(window.staticTexts["Copied. Run it in a terminal."].waitForExistence(timeout: 5))
        capture(window, name: "Coding Agents - MCP setup copied")
    }

    private func assertSkillValue(_ value: Int, toggle: XCUIElement) {
        let predicate = NSPredicate { _, _ in
            toggle.isEnabled && toggle.value as? Int == value
        }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: predicate, object: nil)], timeout: 5), .completed)
    }
}
