import XCTest

final class MergeRestoreScene: SceneBase {
    override class var fixtureName: String {
        "merge-restore"
    }

    func testRestoringToAParentRewritesTheMergeAndNotTheParent() throws {
        let app = try XCTUnwrap(app)
        let file = app.element(AID.FileList.row("settings.txt")).firstMatch
        XCTAssertTrue(file.waitForExistence(timeout: 10), "The merge's file did not appear")

        file.rightClick()
        let restore = app.menuItems["Restore to Parent"].firstMatch
        XCTAssertTrue(restore.waitForExistence(timeout: 5))
        restore.click()
        let firstParent = app.menuItems.matching(NSPredicate(format: "title BEGINSWITH %@", "Parent 1:")).firstMatch
        XCTAssertTrue(firstParent.waitForExistence(timeout: 5))
        firstParent.click()

        let settings = try XCTUnwrap(fixtureURL?.appendingPathComponent("settings.txt"))
        let restored = NSPredicate { _, _ in (try? String(contentsOf: settings, encoding: .utf8)) == "left\n" }
        XCTAssertEqual(
            XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: restored, object: nil)], timeout: 10), .completed,
            "The merge must take its first parent's content"
        )
        XCTAssertTrue(file.waitForNonExistence(timeout: 5), "The merge no longer changes the file")

        let parent = dagRows(of: app).matching(NSPredicate(format: "value CONTAINS %@", "Left settings")).firstMatch
        clickCenter(parent, timeout: 5, message: "The parent left the graph")
        XCTAssertTrue(file.waitForExistence(timeout: 5), "The parent must keep its own change to the file")
    }
}
