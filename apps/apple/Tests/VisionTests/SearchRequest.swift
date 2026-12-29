import XCTest

@testable import SurfacesVision

final class SearchRequestTests: XCTestCase {
    func testSearchQueryTravelsAsASingleParameter() throws {
        let request = try XCTUnwrap(SearchSubmission(" \nأ & b # + ? "))
        XCTAssertEqual(request.query, "أ & b # + ?")
        let parts = try XCTUnwrap(URLComponents(string: request.path))
        XCTAssertEqual(parts.path, "/v1/search")
        XCTAssertEqual(parts.queryItems, [URLQueryItem(name: "q", value: request.query)])
        XCTAssertNil(parts.fragment)
    }

    func testBlankInputIsNotSubmitted() {
        XCTAssertNil(SearchSubmission(" \n\t "))
    }
}
