import XCTest

/// Fixtures are built by `just shell::ui-test-setup` into /tmp/jayjay-test-fixtures; mutating scenes use dedicated generated copies.
class SceneBase: XCTestCase {
    var app: XCUIApplication?
    private(set) var fixtureURL: URL?
    private var isSavingFailure = false

    class var fixtureName: String {
        "simple"
    }

    class var launchEnvironment: [String: String] {
        [:]
    }

    class var opensFixtureOnLaunch: Bool {
        true
    }

    class var ignoresWindowRestoration: Bool {
        true
    }

    class var suppressesRatingPrompts: Bool {
        true
    }

    class var additionalLaunchArguments: [String] {
        []
    }

    /// Scenes find elements by their English labels, whatever the runner's own language is.
    class var languages: String? {
        "(en)"
    }

    class var providesJJIdentity: Bool {
        true
    }

    class var repositoryStoreFixtureName: String {
        "repositories-empty.json"
    }

    class var fixtureRoot: URL {
        URL(
            fileURLWithPath: ProcessInfo.processInfo.environment["JAYJAY_FIXTURE_ROOT"]
                ?? "/tmp/jayjay-test-fixtures",
            isDirectory: true
        )
    }

    /// The sandboxed runner cannot delete the app defaults, so persisted layout is masked through the argument domain.
    class var startsWithDefaultSettings: Bool {
        true
    }

    class var startsWithDefaultLayout: Bool {
        true
    }

    override func setUpWithError() throws {
        continueAfterFailure = false
        let root = Self.fixtureRoot
        // Scenes on the same fixture can run in parallel runner clones, so each class gets its own store instead of sharing one per fixture.
        let reviewStorePath = root.appendingPathComponent("\(Self.fixtureName)-\(Self.self)-review-store.json").path
        try? FileManager.default.removeItem(atPath: reviewStorePath)
        let recentRevsetsPath = root.appendingPathComponent("\(Self.fixtureName)-\(Self.self)-recent-revsets.json").path
        try? FileManager.default.removeItem(atPath: recentRevsetsPath)
        let fetchTimesPath = root.appendingPathComponent("\(Self.fixtureName)-\(Self.self)-fetch-times.json").path
        try? FileManager.default.removeItem(atPath: fetchTimesPath)

        // A runner launched without Xcode has no test configuration naming the app.
        let app = ProcessInfo.processInfo.environment["JAYJAY_UI_TEST_APP"].map { XCUIApplication(url: URL(fileURLWithPath: $0)) } ?? XCUIApplication()
        app.launchEnvironment["JAYJAY_FLOCK_PATH"] = root.appendingPathComponent("flock-empty.json").path
        app.launchEnvironment["JAYJAY_DISABLE_NOTIFICATIONS"] = "1"
        // Ignore restored windows so each test controls its initial app state.
        app.launchArguments = Self.ignoresWindowRestoration
            ? ["-ApplePersistenceIgnoreState", "YES"]
            : []
        if let languages = Self.languages {
            app.launchArguments += ["-AppleLanguages", languages]
        }
        if Self.opensFixtureOnLaunch {
            let fixture = root.appendingPathComponent(Self.fixtureName, isDirectory: true)
            fixtureURL = fixture
            app.launchArguments += ["--repo", fixture.path]
        } else if Self.additionalLaunchArguments.isEmpty {
            app.launchArguments += ["-jayjay.lastOpenedRepo", ""]
        }
        if Self.suppressesRatingPrompts {
            app.launchArguments += ["-jayjay.sponsorDismissed", "YES"]
        }
        if Self.startsWithDefaultSettings {
            // The runner machine's own settings must not decide how a scene's descriptions open.
            app.launchArguments += ["-jayjay.autoExpandDescription", "NO"]
            app.launchArguments += ["-jayjay.hideReviewedFiles", "NO"]
            app.launchArguments += ["-jayjay.sideBySideDiff", "NO"]
            app.launchArguments += ["-jayjay.showAllFileDiffs", "NO"]
            app.launchArguments += ["-jayjay.workspaceTabs", "NO"]
            app.launchArguments += ["-jayjay.diffPaletteLight", ""]
            app.launchArguments += ["-jayjay.diffPaletteDark", ""]
        }
        app.launchArguments += Self.additionalLaunchArguments
        if Self.startsWithDefaultLayout {
            for key in ["jayjay.windowFrame.repo-window", "jayjay.windowFrame.repo-list-window", "jayjay.secondaryPaneWidth", "jayjay.fileColumnWidth", "jayjay.sidebarHidden"] {
                app.launchArguments += ["-\(key)", ""]
            }
        }
        // The runner has no jj identity of its own, and new changes need an author.
        if Self.providesJJIdentity {
            app.launchEnvironment["JJ_USER"] = "JayJay CI"
            app.launchEnvironment["JJ_EMAIL"] = "ci@jayjay.local"
        }
        app.launchEnvironment["JAYJAY_REVIEW_STORE_PATH"] = reviewStorePath
        app.launchEnvironment["JAYJAY_REPOSITORIES_PATH"] = root
            .appendingPathComponent(Self.repositoryStoreFixtureName)
            .path
        app.launchEnvironment["JAYJAY_RECENT_REVSETS_PATH"] = recentRevsetsPath
        app.launchEnvironment["JAYJAY_FETCH_TIMES_PATH"] = fetchTimesPath
        app.launchEnvironment["JAYJAY_SSH_MACHINES_PATH"] = root.appendingPathComponent("ssh_machines.json").path
        for (key, value) in Self.launchEnvironment {
            app.launchEnvironment[key] = value
        }
        dismissJayJayNotifications()
        app.launch()
        self.app = app
        XCTAssertTrue(app.windows.firstMatch.waitForExistence(timeout: 10), "JayJay window did not appear")
    }

    override func tearDownWithError() throws {
        app?.terminate()
        fixtureURL = nil
    }

    // MARK: - Query helpers

    func dagRows(of app: XCUIApplication) -> XCUIElementQuery {
        app.descendants(matching: .any).matching(NSPredicate(format: "identifier BEGINSWITH 'dag.row.'"))
    }

    func waitForDAGRows() throws -> XCUIElementQuery {
        let rows = try dagRows(of: XCTUnwrap(app))
        XCTAssertTrue(rows.firstMatch.waitForExistence(timeout: 10), "DAG never populated")
        return rows
    }

    func fileRows(of app: XCUIApplication) -> XCUIElementQuery {
        app.descendants(matching: .any).matching(NSPredicate(format: "identifier BEGINSWITH 'file.row.'"))
    }

    func waitForWindowCount(_ count: Int, in app: XCUIApplication, timeout: TimeInterval = 5) -> Bool {
        wait(for: NSPredicate { _, _ in app.windows.count == count }, object: nil, timeout: timeout)
    }

    func waitForHittable(_ element: XCUIElement, isHittable: Bool, timeout: TimeInterval = 5) -> Bool {
        wait(
            for: NSPredicate(format: "isHittable == %@", NSNumber(value: isHittable)),
            object: element,
            timeout: timeout
        )
    }

    private func wait(for predicate: NSPredicate, object: Any?, timeout: TimeInterval) -> Bool {
        XCTWaiter().wait(
            for: [XCTNSPredicateExpectation(predicate: predicate, object: object)],
            timeout: timeout
        ) == .completed
    }

    func scroll(
        _ viewport: XCUIElement,
        by deltaY: CGFloat,
        following followers: [XCUIElement],
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        XCTAssertTrue(viewport.waitForExistence(timeout: 5), "Scroll viewport did not appear", file: file, line: line)
        let bars = [viewport.scrollBars.firstMatch] + followers
        let initialValues = try bars.map { try XCTUnwrap($0.value as? Double, "Expected a numeric scroll position", file: file, line: line) }
        let moved = { (count: Int) in
            NSPredicate { _, _ in
                zip(bars, initialValues).prefix(count).allSatisfy { bar, initial in
                    guard let current = bar.value as? Double else { return false }
                    return current != initial
                }
            }
        }
        let center = viewport.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        // A slow runner can deliver the wheel event before the pointer reaches the viewport, so send it again when the viewport itself stayed put.
        for _ in 0 ..< 2 {
            center.hover()
            center.scroll(byDeltaX: 0, deltaY: deltaY)
            if wait(for: moved(1), object: nil, timeout: 2) {
                break
            }
        }
        XCTAssertTrue(
            wait(for: moved(bars.count), object: nil, timeout: 5),
            "Scroll viewport and followers did not move from \(initialValues); current positions: \(bars.map { String(describing: $0.value) })",
            file: file,
            line: line
        )
    }

    /// A machine's first launch of a build posts a persistent "Dock Tile Extension Added" alert over the top-right of the screen, where a click opens System Settings instead of reaching the app.
    private func dismissJayJayNotifications() {
        let alerts = XCUIApplication(bundleIdentifier: "com.apple.notificationcenterui").dialogs.scrollViews.groups
            .matching(NSPredicate(format: "label CONTAINS 'JayJay'"))
        // CI runners have no Notification Center: an existence check stays quiet there, while listing the alerts would fail the test.
        guard alerts.firstMatch.exists else { return }
        // Last to first, since closing an alert moves the ones after it up an index.
        for alert in alerts.allElementsBoundByIndex.reversed() {
            // The close button only joins the accessibility tree while the pointer is over the alert.
            alert.hover()
            let close = alert.buttons["Close"]
            if close.waitForExistence(timeout: 2) {
                close.click()
            }
        }
    }

    func clickDockItem(file: StaticString = #filePath, line: UInt = #line) {
        let tiles = XCUIApplication(bundleIdentifier: "com.apple.dock").dockItems.matching(identifier: "JayJay")
        XCTAssertTrue(
            tiles.firstMatch.waitForExistence(timeout: 3),
            "JayJay was not present in the Dock",
            file: file,
            line: line
        )
        // An installed JayJay keeps its own pinned tile; the app under test is the one the Dock appended last.
        tiles.element(boundBy: tiles.count - 1).click()
    }

    func clickCenter(
        _ element: XCUIElement,
        timeout: TimeInterval = 5,
        message: String = "Element did not appear",
        file: StaticString = #filePath,
        line: UInt = #line
    ) {
        XCTAssertTrue(element.waitForExistence(timeout: timeout), message, file: file, line: line)
        element.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).click()
    }

    func rightClickCenter(
        _ element: XCUIElement,
        timeout: TimeInterval = 5,
        message: String = "Element did not appear",
        file: StaticString = #filePath,
        line: UInt = #line
    ) {
        XCTAssertTrue(element.waitForExistence(timeout: timeout), message, file: file, line: line)
        element.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).rightClick()
    }

    func repositoryTitleButton(in window: XCUIElement) -> XCUIElement {
        window.toolbars.buttons[AID.Toolbar.repositoryTitle].firstMatch
    }

    func openRepositoryTitlePicker(in window: XCUIElement) {
        let titleButton = repositoryTitleButton(in: window)
        XCTAssertTrue(titleButton.waitForExistence(timeout: 10), "Repository title button missing")
        titleButton.click()
    }

    func openWorkspaceTitlePicker(in window: XCUIElement) {
        let titleButton = window.toolbars.buttons[AID.Toolbar.workspaceTitle].firstMatch
        XCTAssertTrue(titleButton.waitForExistence(timeout: 10), "Workspace title button missing")
        titleButton.click()
    }

    func activateWindow(named identifier: String, in app: XCUIApplication) throws {
        app.menuBars.menuBarItems["Window"].click()
        let items = app.menuItems.matching(identifier: identifier)
        XCTAssertTrue(items.firstMatch.waitForExistence(timeout: 3), "Window menu item \(identifier) missing")
        let item = try XCTUnwrap(
            items.allElementsBoundByIndex.first(where: \.isHittable),
            "Window menu item \(identifier) was not actionable"
        )
        item.click()
    }

    func chooseRepositoryList(in app: XCUIApplication, from window: XCUIElement) {
        let repoList = app.buttons[AID.Picker.row("repo-list")].firstMatch
        openRepositoryTitlePicker(in: window)
        if !repoList.waitForExistence(timeout: 3) {
            // AppKit can swallow the first toolbar click while another window is finishing its close transition.
            keyStroke(.escape)
            openRepositoryTitlePicker(in: window)
        }
        XCTAssertTrue(repoList.waitForExistence(timeout: 3), "Repository List row missing")
        repoList.click()
    }

    func settingsWindow(in app: XCUIApplication) -> XCUIElement {
        app.windows.containing(.any, identifier: AID.Settings.sidebar).firstMatch
    }

    func selectSettingsPage(_ id: String, in app: XCUIApplication) {
        let page = app.descendants(matching: .any)[AID.Settings.page(id)].firstMatch
        XCTAssertTrue(page.waitForExistence(timeout: 5), "Settings page \(id) missing")
        page.click()
    }

    func capture(_ element: XCUIElement, name: String) {
        if ProcessInfo.processInfo.environment["JAYJAY_UI_TEST_SKIP_CAPTURES"] == "1" { return }
        let screenshot = element.screenshot()
        save(screenshot.pngRepresentation, as: "\(name).png")
        let attachment = XCTAttachment(screenshot: screenshot)
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
    }

    override func record(_ issue: XCTIssue) {
        // Capturing can report an issue of its own, which must not capture again.
        if !isSavingFailure {
            isSavingFailure = true
            save(XCUIScreen.main.screenshot().pngRepresentation, as: "failure.png")
            if let app, app.state != .notRunning {
                save(Data(app.debugDescription.utf8), as: "failure.txt")
            }
            isSavingFailure = false
        }
        super.record(issue)
    }

    /// A run without Xcode has no result bundle, so its launcher names a directory the sandboxed runner can write.
    func save(_ data: @autoclosure () -> Data, as fileName: String) {
        guard let artifacts = ProcessInfo.processInfo.environment["JAYJAY_UI_TEST_ARTIFACTS"] else { return }
        let test = name.trimmingCharacters(in: CharacterSet(charactersIn: "-[]")).replacingOccurrences(of: " ", with: "/")
        let directory = URL(fileURLWithPath: artifacts, isDirectory: true).appendingPathComponent(test, isDirectory: true)
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try? data().write(to: directory.appendingPathComponent(fileName))
    }

    // MARK: - Key input

    /// On a cold CI runner the click that follows the first paste is occasionally dropped, and the next keystrokes would land in the field focused before it.
    func focus(_ input: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        for _ in 0 ..< 2 {
            input.click()
            if wait(for: NSPredicate(format: "hasKeyboardFocus == YES"), object: input, timeout: 2) {
                return
            }
        }
        XCTFail("\(input) did not take keyboard focus", file: file, line: line)
    }

    /// Types via the pasteboard: XCUIElement.typeText is flaky against custom key handling.
    @nonobjc
    func paste(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        keyStroke("v", modifiers: [.command])
    }

    func keyStroke(_ key: XCUIKeyboardKey, modifiers: XCUIElement.KeyModifierFlags = []) {
        app?.typeKey(key, modifierFlags: modifiers)
    }

    @nonobjc
    func keyStroke(_ key: String, modifiers: XCUIElement.KeyModifierFlags = []) {
        app?.typeKey(key, modifierFlags: modifiers)
    }
}
