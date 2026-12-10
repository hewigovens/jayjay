@testable import JayJay
import XCTest

final class RepositoryLinkTests: XCTestCase {
    func testReadsTheRepositoryAndWhatToShow() throws {
        let link = try XCTUnwrap(link("jayjay://open?path=%2FUsers%2Fme%2Fmy%20repo&revset=%3A%3A%40&change=%40-&file=sub%20dir%2Fb.txt"))
        XCTAssertEqual(link.path, "/Users/me/my repo")
        XCTAssertEqual(link.revset, "::@")
        XCTAssertEqual(link.change, "@-")
        XCTAssertEqual(link.file, "sub dir/b.txt")
        XCTAssertTrue(link.navigates)

        let plain = try XCTUnwrap(self.link("jayjay://open?path=%2Ftmp%2Frepo&revset="))
        XCTAssertEqual(plain.path, "/tmp/repo")
        XCTAssertFalse(plain.navigates)

        XCTAssertNil(self.link("jayjay://open?revset=all()"))
        XCTAssertNil(self.link("jayjay://diff-context/expand/1?path=%2Ftmp%2Frepo"))
    }

    private func link(_ string: String) -> RepositoryLink? {
        URL(string: string).flatMap(RepositoryLink.init)
    }
}
