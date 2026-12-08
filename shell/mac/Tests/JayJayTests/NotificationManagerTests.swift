import Foundation
@testable import JayJay
import UserNotifications
import XCTest

@MainActor
final class NotificationManagerTests: XCTestCase {
    func testPostsWhenInactiveAndRequestsAuthorizationOnce() async {
        let client = FakeNotificationCenterClient(status: .notDetermined, grantOnRequest: true)
        let manager = NotificationManager(
            client: client,
            isEnabled: { true },
            isRepoWindowActive: { _ in false },
            onOpenRepo: { _, _ in },
            activateApp: {}
        )

        let notification = makeNotification(targetChangeId: "abc123")
        let postedFirst = await manager.post(notification)
        let postedSecond = await manager.post(notification)

        XCTAssertTrue(postedFirst)
        XCTAssertTrue(postedSecond)
        XCTAssertEqual(client.requestAuthorizationCalls, 1)
        XCTAssertEqual(manager.authorizationStatus, .authorized)
        XCTAssertEqual(client.addedRequests.count, 2)

        let request = client.addedRequests[0]
        XCTAssertEqual(request.identifier, "remote-updates:/tmp/repo-a/.jj/repo")
        XCTAssertEqual(request.content.subtitle, "repo-a")
        XCTAssertEqual(request.content.threadIdentifier, "/tmp/repo-a/.jj/repo")
        XCTAssertEqual(request.content.userInfo[NotificationManager.UserInfoKey.repoPath] as? String, "/tmp/repo-a")
        XCTAssertEqual(request.content.userInfo[NotificationManager.UserInfoKey.targetChangeId] as? String, "abc123")
        XCTAssertNil(request.content.sound)
    }

    func testSuppressesWhenActiveDisabledOrDenied() async {
        let client = FakeNotificationCenterClient(status: .notDetermined, grantOnRequest: true)
        var enabled = true
        var active = true
        let manager = NotificationManager(
            client: client,
            isEnabled: { enabled },
            isRepoWindowActive: { _ in active },
            onOpenRepo: { _, _ in },
            activateApp: {}
        )

        let postedWhileActive = await manager.post(makeNotification())
        active = false
        enabled = false
        let postedWhileDisabled = await manager.post(makeNotification())

        enabled = true
        client.status = .denied
        let postedWhileDenied = await manager.post(makeNotification())

        XCTAssertFalse(postedWhileActive)
        XCTAssertFalse(postedWhileDisabled)
        XCTAssertFalse(postedWhileDenied)
        XCTAssertEqual(client.requestAuthorizationCalls, 0)
        XCTAssertTrue(client.addedRequests.isEmpty)
        XCTAssertEqual(manager.authorizationStatus, .denied)
    }

    func testPresentationAndActivationRespectWindowState() {
        let activePaths: Set<String> = ["/tmp/active"]
        var opened: [(String, String?)] = []
        let manager = NotificationManager(
            client: nil,
            isEnabled: { true },
            isRepoWindowActive: { activePaths.contains($0) },
            onOpenRepo: { opened.append(($0, $1)) },
            activateApp: {}
        )

        XCTAssertEqual(manager.presentationOptions(forRepoPath: "/tmp/active", hasSound: true), [])
        XCTAssertEqual(manager.presentationOptions(forRepoPath: "/tmp/inactive", hasSound: false), [.banner, .list])
        XCTAssertEqual(manager.presentationOptions(forRepoPath: "/tmp/inactive", hasSound: true), [.banner, .list, .sound])

        manager.handleNotificationActivation(repoPath: nil, targetChangeId: nil)
        manager.handleNotificationActivation(repoPath: "", targetChangeId: "ignored")
        manager.handleNotificationActivation(repoPath: "/tmp/repo-a", targetChangeId: "chg123")
        XCTAssertEqual(opened.count, 1)
        XCTAssertEqual(opened[0].0, "/tmp/repo-a")
        XCTAssertEqual(opened[0].1, "chg123")
    }

    func testSiblingWorkspacesShareRemoteUpdateDeduplication() async {
        let client = FakeNotificationCenterClient(status: .authorized, grantOnRequest: true)
        let manager = NotificationManager(
            client: client,
            isEnabled: { true },
            isRepoWindowActive: { _ in false },
            onOpenRepo: { _, _ in },
            activateApp: {}
        )
        let storePath = "/tmp/repo-a/.jj/repo"

        let firstPosted = await manager.handleRemoteUpdates(["main@origin"], repoPath: "/tmp/repo-a", storePath: storePath, repoName: "repo-a")
        let secondPosted = await manager.handleRemoteUpdates(["main@origin"], repoPath: "/tmp/repo-a-ws2", storePath: storePath, repoName: "repo-a-ws2")

        XCTAssertTrue(firstPosted)
        XCTAssertFalse(secondPosted)
        XCTAssertEqual(client.addedRequests.count, 1)
        XCTAssertEqual(client.addedRequests.first?.identifier, "remote-updates:\(storePath)")
    }

    func testRemoteUpdateTrackerDeduplicatesAndResetsAfterClear() {
        var tracker = RemoteUpdateNotificationTracker()

        XCTAssertNil(tracker.consume(updates: []))
        XCTAssertEqual(tracker.consume(updates: ["main@origin"]), ["main@origin"])
        XCTAssertNil(tracker.consume(updates: ["main@origin"]))
        XCTAssertEqual(tracker.consume(updates: ["feat@origin", "main@origin"]), ["feat@origin", "main@origin"])
        XCTAssertNil(tracker.consume(updates: ["main@origin"]))
        XCTAssertNil(tracker.consume(updates: []))
        XCTAssertEqual(tracker.consume(updates: ["main@origin"]), ["main@origin"])
    }

    private func makeNotification(targetChangeId: String? = nil) -> AppNotification {
        AppNotification(
            kind: .remoteUpdates,
            repoPath: "/tmp/repo-a",
            storePath: "/tmp/repo-a/.jj/repo",
            repoName: "repo-a",
            title: "Remote updates available",
            body: "Changed on the remote: main@origin",
            targetChangeId: targetChangeId
        )
    }
}

private final class FakeNotificationCenterClient: NotificationCenterClient {
    var status: NotificationAuthorizationStatus
    let grantOnRequest: Bool
    private(set) var requestAuthorizationCalls = 0
    private(set) var addedRequests: [UNNotificationRequest] = []

    init(status: NotificationAuthorizationStatus, grantOnRequest: Bool) {
        self.status = status
        self.grantOnRequest = grantOnRequest
    }

    func setDelegate(_: (any UNUserNotificationCenterDelegate)?) {}

    func authorizationStatus() async -> NotificationAuthorizationStatus {
        status
    }

    func requestAuthorization(options _: UNAuthorizationOptions) async -> Bool {
        requestAuthorizationCalls += 1
        status = grantOnRequest ? .authorized : .denied
        return grantOnRequest
    }

    func add(_ request: UNNotificationRequest) async {
        addedRequests.append(request)
    }

    func removeDeliveredNotifications(withIdentifiers _: [String]) {}
}
