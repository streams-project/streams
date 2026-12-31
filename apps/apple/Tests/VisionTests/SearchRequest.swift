import Contract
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

    func testSearchRecommendationsPreserveServerOrderAndTitle() throws {
        let first = Tile.with { $0.title = try! TitleKey("movie:9"); $0.name = "Zulu" }
        let second = Tile.with { $0.title = try! TitleKey("tv:2"); $0.name = "Alpha" }
        let screen = Screen.with {
            $0.name = .search
            $0.sections = [
                Contract.Section.with {
                    $0.id = "recommended"
                    $0.kind = .grid
                    $0.title = "Server Recommendations"
                    $0.tiles = [first, second]
                }
            ]
        }
        let decoded = recommendedSearch(screen)
        XCTAssertEqual(decoded.title, "Server Recommendations")
        XCTAssertEqual(decoded.tiles.map(\.name), ["Zulu", "Alpha"])

        let missing = recommendedSearch(nil)
        XCTAssertNil(missing.title)
        XCTAssertEqual(missing.tiles, [])
    }

    func testEmptyBrowseCopyOnlyAppliesToGamesAndMine() {
        XCTAssertEqual(emptyBrowseWord(for: "games"), "games.soon")
        XCTAssertEqual(emptyBrowseWord(for: "mine"), "mine.empty")
        XCTAssertNil(emptyBrowseWord(for: "home"))
        XCTAssertNil(emptyBrowseWord(for: "series"))
    }

    /// The menu lists a genre for films and again for series; the page of search offers its name once.
    func testEachGenreIsOfferedOnce() {
        let nav = [
            NavItem(id: "home", label: "Home", screen: .home),
            NavItem(genre: "film.crime", id: "f-crime", label: "Crime", screen: .genre),
            NavItem(genre: "film.drama", id: "f-drama", label: "Dramas", screen: .genre),
            NavItem(genre: "series.crime", id: "s-crime", label: "Crime", screen: .genre),
        ]
        XCTAssertEqual(genresOf(nav).map(\.id), ["f-crime", "f-drama"])
    }
}
