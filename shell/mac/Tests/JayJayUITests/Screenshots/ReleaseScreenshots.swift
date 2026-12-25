import XCTest

/// Captures the public screenshots in docs/imgs from the scripts/screenshot-fixture.sh repository; see agents/release.md.
final class ReleaseScreenshots: ScreenshotScene {
    // MARK: - Main window

    func testHome() throws {
        let app = try XCTUnwrap(app)
        selectChange("include transfer time", in: app)
        selectFile("src/routes.rs", in: app)
        XCTAssertTrue(app.buttons[AID.Diff.layoutToggle].waitForExistence(timeout: 5), "Diff layout toggle missing")
        capture("home", frame: mainFrame)
    }

    func testMovedCode() throws {
        let app = try XCTUnwrap(app)
        selectChange("group route helpers", in: app)
        selectFile("src/routes.rs", in: app)
        capture("moved-code", frame: mainFrame)
    }

    func testMermaid() throws {
        let app = try XCTUnwrap(app)
        selectFile("docs/routing.md", in: app)
        clickCenter(app.buttons[AID.Diff.preview], message: "Markdown preview missing")
        XCTAssertTrue(app.webViews.firstMatch.waitForExistence(timeout: 5), "Rendered Markdown missing")
        capture("mermaid", frame: mainFrame)
    }

    func testReview() throws {
        let app = try XCTUnwrap(app)
        selectFile("src/stations.rs", in: app)
        let gutter = app.textViews[AID.Diff.gutter]
        XCTAssertTrue(gutter.waitForExistence(timeout: 5), "Diff gutter did not appear")
        let addNote = app.menuItems[AID.Diff.addReviewNote]
        for _ in 0 ..< 3 where !addNote.exists {
            gutter.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 12, dy: 12)).rightClick()
            if !addNote.waitForExistence(timeout: 3) {
                keyStroke(.escape)
            }
        }
        clickCenter(addNote, message: "Add Review Note missing")
        XCTAssertTrue(app.textViews[AID.ReviewNote.body].waitForExistence(timeout: 5), "Note editor missing")
        paste("Should plan_route call this before filtering candidates?")
        clickCenter(app.buttons[AID.ReviewNote.save], message: "Add Note missing")
        settle()
        gutter.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 12, dy: 12)).click()
        clickCenter(app.buttons[AID.FileList.review("README.md")], message: "README review control missing")
        selectFile("src/stations.rs", in: app)
        let files = app.element(AID.FileList.column).frame
        let frame = CGRect(x: files.minX, y: mainFrame.minY + 52, width: mainFrame.maxX - files.minX, height: 300)
        capture("review", frame: frame)
    }

    func testSideBySide() throws {
        let app = try XCTUnwrap(app)
        selectChange("include transfer time", in: app)
        selectFile("src/routes.rs", in: app)
        let toggle = app.buttons[AID.Diff.layoutToggle]
        XCTAssertTrue(toggle.waitForExistence(timeout: 5), "Diff layout toggle missing")
        let unifiedLabel = toggle.label
        clickCenter(toggle, message: "Diff layout toggle missing")
        let switched = NSPredicate(format: "label != %@", unifiedLabel)
        XCTAssertEqual(XCTWaiter().wait(for: [expectation(for: switched, evaluatedWith: toggle)], timeout: 5), .completed, "Side-by-side diff missing")
        capture("side-by-side", frame: mainFrame)
    }

    func testDivergentDiff() throws {
        let app = try XCTUnwrap(app)
        selectLowChange("comfort (weighted)", in: app)
        capture("divergent-diff", frame: mainFrame)
    }

    func testResolveDivergence() throws {
        try skipUnlessEnglish()
        let app = try XCTUnwrap(app)
        selectLowChange("comfort (weighted)", in: app)
        rightClickCenter(row("comfort (weighted)", in: app))
        clickCenter(app.menuItems["Resolve Divergent Change…"], message: "Resolve Divergent Change missing")
        let sheet = app.sheets.firstMatch
        XCTAssertTrue(sheet.buttons[AID.Converge.apply].waitForExistence(timeout: 10), "Divergence sheet missing")
        capture("resolve-divergence", window: sheet)
    }

    func testMergeSelected() throws {
        try skipUnlessEnglish()
        let app = try XCTUnwrap(app)
        selectChange("prefer the fastest", in: app)
        XCUIElement.perform(withKeyModifiers: .command) {
            self.row("include transfer time", in: app).click()
        }
        XCTAssertTrue(app.element(AID.Compare.banner).waitForExistence(timeout: 5), "Compare banner missing")
        rightClickCenter(row("include transfer time", in: app))
        let merge = app.menuItems["Merge 2 Selected"]
        XCTAssertTrue(merge.waitForExistence(timeout: 5), "Merge selection menu missing")
        XCTAssertTrue(merge.isEnabled, "Ancestor and descendant merge unavailable")
        merge.hover()
        keyStroke(.rightArrow)
        keyStroke(.downArrow)
        capture("merge-selected", frame: mainFrame)
    }

    func testInterdiff() throws {
        let app = try XCTUnwrap(app)
        selectChange("prefer the fastest", in: app)
        XCUIElement.perform(withKeyModifiers: .command) {
            self.row("include transfer time", in: app).click()
        }
        XCTAssertTrue(app.element(AID.Compare.banner).waitForExistence(timeout: 5), "Compare banner missing")
        selectFile("src/routes.rs", in: app)
        capture("interdiff", frame: mainFrame)
    }

    func testDiffEdit() throws {
        let app = try XCTUnwrap(app)
        selectChange("include transfer time", in: app)
        clickCenter(app.buttons[AID.DiffEdit.open], message: "Edit Diff missing")
        XCTAssertTrue(app.buttons[AID.DiffEdit.cancel].waitForExistence(timeout: 5), "Diff Edit did not open")
        capture("diff-edit", frame: mainFrame)
    }

    func testConflictResolution() throws {
        let app = try XCTUnwrap(app)
        selectChange("merge rail and ferry", in: app)
        selectFile("src/timetable.rs", in: app)
        XCTAssertTrue(app.textViews[AID.Diff.text].firstMatch.waitForExistence(timeout: 10), "Conflict diff text missing")
        let window = mainWindow(app)
        let left = app.element(AID.FileList.column).frame.maxX + 1
        let frame = CGRect(x: left, y: window.frame.minY + 52, width: window.frame.maxX - left, height: 500)
        capture("conflict-resolution", window: window, frame: frame)
    }

    func testConflictResolver() throws {
        let app = try XCTUnwrap(app)
        selectChange("merge rail and ferry", in: app)
        clickCenter(app.popUpButtons[AID.Conflict.resolveInJayJay("src/timetable.rs")].buttons.firstMatch, timeout: 10, message: "Edit in JayJay missing")
        XCTAssertTrue(app.element(AID.Conflict.editorPreparing).waitForNonExistence(timeout: 60))
        XCTAssertTrue(app.staticTexts[AID.Conflict.editorModal].waitForExistence(timeout: 10), "Conflict editor missing")
        // The pointer rests on a source header after the click, and its tooltip would cover the code.
        mainWindow(app).coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.95)).hover()
        capture("conflict-resolver", frame: mainFrame)
    }

    func testEvolog() throws {
        let app = try XCTUnwrap(app)
        relaunch(app, enabling: ["-jayjay.showsOperationLog"])
        rightClickCenter(row("include transfer time", in: app))
        XCTAssertTrue(app.menuItems.firstMatch.waitForExistence(timeout: 3), "Change menu missing")
        keyStroke("v")
        let toggle = app.element(AID.Evolog.hideSnapshots).firstMatch
        XCTAssertTrue(toggle.waitForExistence(timeout: 5), "Evolution did not open")
        let versions = (0 ..< 8).map { app.element(AID.Evolog.version($0)).firstMatch }
        let oldest = try XCTUnwrap(versions.last { $0.exists }, "No evolution versions")
        oldest.click()
        capture("evolog", frame: mainFrame)
    }

    func testStackedPr() throws {
        try skipUnlessEnglish()
        let app = try XCTUnwrap(app)
        rightClickCenter(row("include transfer time", in: app))
        clickCenter(app.menuItems["Create / Update Stacked PRs…"], message: "Stacked PRs menu item missing")
        XCTAssertTrue(app.element(AID.Panel.stackedPullRequests).waitForExistence(timeout: 10), "Stacked PR panel missing")
        capture("stacked-pr", frame: mainFrame)
    }

    func testStackedPrMenu() throws {
        try skipUnlessEnglish()
        let app = try XCTUnwrap(app)
        selectChange("include transfer time", in: app)
        rightClickCenter(row("include transfer time", in: app))
        let item = app.menuItems["Create / Update Stacked PRs…"]
        XCTAssertTrue(item.waitForExistence(timeout: 3), "Stacked PRs menu item missing")
        item.hover()
        capture("stacked-pr-menu", frame: mainFrame)
    }

    // MARK: - Windows and panels

    func testBookmarkManager() throws {
        let app = try XCTUnwrap(app)
        keyStroke("b", modifiers: [.command, .shift])
        XCTAssertTrue(app.element(AID.Panel.bookmarkManager).waitForExistence(timeout: 5), "Bookmark Manager missing")
        capture("bookmark-manager", frame: mainFrame)
    }

    func testOperationLog() throws {
        let app = try XCTUnwrap(app)
        // Hiding the sidebar gives the pane its default width.
        relaunch(app, enabling: ["-jayjay.showsOperationLog", "-jayjay.sidebarHidden"])
        XCTAssertTrue(app.element(AID.Panel.operationLog).waitForExistence(timeout: 15), "Operation Log missing")
        settle()
        capture("undo-operation-log", frame: mainFrame)
    }

    func testCommandPalette() throws {
        let app = try XCTUnwrap(app)
        selectLowChange("try weighted routing", in: app)
        let field = openPalette(app)
        paste("bookmark")
        capture("command-palette", frame: palette(app))
        field.click()
        keyStroke("a", modifiers: [.command])
        paste("jj ")
        capture("command-palette-jj-raw", frame: palette(app))
    }

    func testWorkspaces() throws {
        let app = try XCTUnwrap(app)
        openWorkspaceTitlePicker(in: mainWindow(app))
        let picker = app.dialogs.containing(.any, identifier: AID.Picker.row("ws-route-experiment")).firstMatch
        XCTAssertTrue(picker.waitForExistence(timeout: 5), "Workspace picker missing")
        // Moving off the title button keeps its tooltip out of the capture.
        mainWindow(app).coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.8)).hover()
        capture("workspaces", frame: picker.frame)
    }

    func testSettingsOtherPages() throws {
        let app = try XCTUnwrap(app)
        keyStroke(",", modifiers: [.command])
        let pages = [
            ("fonts", "fonts"), ("diff", "diff"), ("workflow", "workflow"),
            ("jujutsu", "jj"), ("about", "about")
        ]
        for (page, name) in pages {
            selectSettingsPage(page, in: app)
            settle()
            capture("settings-\(name)", frame: settingsWindow(in: app).frame)
        }
    }

    func testWorkspaceActions() throws {
        let app = try XCTUnwrap(app)
        openWorkspaceTitlePicker(in: mainWindow(app))
        let workspace = app.element(AID.Picker.row("ws-route-experiment")).firstMatch
        XCTAssertTrue(workspace.waitForExistence(timeout: 5), "Workspace row missing")
        rightClickCenter(workspace)
        XCTAssertTrue(app.menuItems[AID.Picker.filterByWorkspace].waitForExistence(timeout: 5), "Workspace filter action missing")
        capture("workspace-actions", frame: mainFrame)
    }

    func testSettingsDataPrivacy() throws {
        let app = try XCTUnwrap(app)
        keyStroke(",", modifiers: [.command])
        selectSettingsPage("dataPrivacy", in: app)
        XCTAssertTrue(settingsWindow(in: app).staticTexts[AID.Settings.diagnostics].waitForExistence(timeout: 5), "Diagnostics section missing")
        capture("settings-data-privacy", frame: settingsWindow(in: app).frame)
    }

    func testSettingsAppearance() throws {
        let app = try XCTUnwrap(app)
        keyStroke(",", modifiers: [.command])
        selectSettingsPage("appearance", in: app)
        capture("settings-appearance", window: settingsWindow(in: app))
    }

    func testSettingsShortcuts() throws {
        let app = try XCTUnwrap(app)
        keyStroke(",", modifiers: [.command])
        selectSettingsPage("shortcuts", in: app)
        XCTAssertTrue(settingsWindow(in: app).textFields[AID.Shortcuts.search].waitForExistence(timeout: 5), "Shortcut search missing")
        capture("settings-shortcuts", window: settingsWindow(in: app))
    }

    func testSettingsIntegrations() throws {
        let app = try XCTUnwrap(app)
        keyStroke(",", modifiers: [.command])
        selectSettingsPage("integrations", in: app)
        let signIn = settingsWindow(in: app).buttons[AID.Settings.forgeSignIn].firstMatch
        XCTAssertTrue(signIn.waitForExistence(timeout: 5), "Forge sign-in controls missing")
        capture("settings-coding-agents", frame: settingsWindow(in: app).frame)
        settingsWindow(in: app).scrollViews.containing(.button, identifier: AID.Settings.forgeSignIn).firstMatch.scroll(byDeltaX: 0, deltaY: -600)
        capture("settings-integrations", frame: settingsWindow(in: app).frame)
    }

    func testBisect() throws {
        let app = try XCTUnwrap(app)
        _ = openPalette(app)
        paste("bisect")
        keyStroke(.return)
        let range = app.textFields[AID.Bisect.sheetRange]
        XCTAssertTrue(range.waitForExistence(timeout: 5), "Bisect setup missing")
        range.click()
        paste("main..faster-routes")
        app.buttons[AID.Bisect.sheetStart].click()
        XCTAssertTrue(app.buttons[AID.Bisect.good].waitForExistence(timeout: 10), "Bisect did not start")
        capture("bisect", frame: mainFrame)
        app.buttons[AID.Bisect.stop].click()
        XCTAssertTrue(app.buttons[AID.Bisect.good].waitForNonExistence(timeout: 10), "Bisect did not stop")
    }

    func testCloneRepository() throws {
        let app = try XCTUnwrap(app)
        openRepositoryTitlePicker(in: mainWindow(app))
        clickCenter(app.element(AID.Picker.row("clone-repo")).firstMatch, message: "Clone action missing")
        let window = app.windows.containing(.textField, identifier: AID.CloneRepository.sourceField).firstMatch
        XCTAssertTrue(window.waitForExistence(timeout: 5), "Clone window missing")
        let source = window.textFields[AID.CloneRepository.sourceField]
        source.click()
        paste("https://github.com/jayjay-demo/flightdeck.git")
        let name = window.textFields[AID.CloneRepository.nameField]
        name.click()
        keyStroke("a", modifiers: [.command])
        paste("flightdeck-clone")
        capture("clone-repository", frame: window.frame)
    }

    func testIdentitySetup() throws {
        let app = try XCTUnwrap(app)
        keyStroke(",", modifiers: [.command])
        selectSettingsPage("jujutsu", in: app)
        let edit = app.buttons[AID.Settings.identitySetUp]
        XCTAssertTrue(edit.waitForExistence(timeout: 5), "Identity control missing")
        capture("settings-jj", frame: settingsWindow(in: app).frame)
        edit.click()
        let name = app.textFields[AID.Settings.identityName]
        XCTAssertTrue(name.waitForExistence(timeout: 5), "Identity sheet missing")
        capture("identity-setup", frame: settingsWindow(in: app).frame)
    }

    func testFileHistory() throws {
        let app = try XCTUnwrap(app)
        selectChange("include transfer time", in: app)
        rightClickCenter(app.element(AID.FileList.row("src/routes.rs")).firstMatch)
        XCTAssertTrue(app.menuItems.firstMatch.waitForExistence(timeout: 3), "File menu missing")
        keyStroke("h")
        let window = app.windows["file-history-window"]
        XCTAssertTrue(window.waitForExistence(timeout: 5), "File History window missing")
        let newest = app.element(AID.FileHistory.row(0)).firstMatch
        XCTAssertTrue(newest.waitForExistence(timeout: 5), "File History revisions missing")
        newest.click()
        app.buttons[AID.FileHistory.pinBase].click()
        let older = app.element(AID.FileHistory.row(2)).firstMatch
        XCTAssertTrue(older.waitForExistence(timeout: 5), "Older File History revision missing")
        older.click()
        app.element(AID.FileHistory.swap).click()
        capture("file-history", frame: window.frame)
    }

    // MARK: - Helpers

    /// The change context menu is an NSHostingMenu, which drops accessibility identifiers, so these scenes find the item by its English title.
    private func skipUnlessEnglish() throws {
        try XCTSkipIf(Self.languages != "(en)", "Context menu scenes match English menu titles")
    }

    private func mainWindow(_ app: XCUIApplication) -> XCUIElement {
        app.windows.firstMatch
    }

    private func palette(_ app: XCUIApplication) -> CGRect {
        let field = app.textFields[AID.Palette.textField]
        for query in [app.dialogs, app.windows] {
            let panel = query.containing(.textField, identifier: AID.Palette.textField).firstMatch
            if panel.exists {
                return panel.frame
            }
        }
        return CGRect(x: field.frame.minX - 40, y: field.frame.minY - 12, width: 520, height: 360)
    }

    private func row(_ subject: String, in app: XCUIApplication) -> XCUIElement {
        app.element(AID.DAG.row(Self.fixtureRowId(for: subject))).firstMatch
    }

    private func selectChange(_ subject: String, in app: XCUIApplication) {
        let target = row(subject, in: app)
        let graph = app.scrollViews.containing(NSPredicate(format: "identifier BEGINSWITH 'dag.row.'")).firstMatch
        XCTAssertTrue(target.waitForExistence(timeout: 10), "Change \(subject) missing")
        // The capture window shows only the top of the graph, so lower rows are scrolled into view first.
        let visible = { graph.frame.insetBy(dx: 0, dy: 8).contains(CGPoint(x: target.frame.midX, y: target.frame.midY)) }
        for _ in 0 ..< 8 where !visible() {
            graph.scroll(byDeltaX: 0, deltaY: -200)
            settle()
        }
        XCTAssertTrue(visible(), "Change \(subject) did not scroll into view")
        clickCenter(target, timeout: 10, message: "Change \(subject) missing")
        settle()
    }

    /// Leaving the working copy hides the commit box, so rows near the bottom of the graph fit on screen.
    private func selectLowChange(_ subject: String, in app: XCUIApplication) {
        selectChange("merge rail and ferry", in: app)
        selectChange(subject, in: app)
    }

    private func selectFile(_ path: String, in app: XCUIApplication) {
        let file = app.descendants(matching: .any).matching(NSPredicate(format: "identifier == %@", AID.FileList.row(path))).firstMatch
        clickCenter(file, timeout: 10, message: "\(path) row missing")
        XCTAssertTrue(app.element(AID.Diff.section).waitForExistence(timeout: 5), "Diff did not load")
        settle()
    }

    private func openPalette(_ app: XCUIApplication) -> XCUIElement {
        keyStroke("p", modifiers: [.command, .shift])
        let field = app.textFields[AID.Palette.textField]
        XCTAssertTrue(field.waitForExistence(timeout: 5), "Command palette missing")
        return field
    }
}
