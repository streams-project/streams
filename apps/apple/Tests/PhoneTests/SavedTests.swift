#if canImport(UIKit)
import Contract
import CryptoKit
import Foundation
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import Adapters
@testable import SurfacesPhone

private let film = try! TitleKey("movie:7")
private let series = try! TitleKey("tv:9")

private func kept(_ title: TitleKey, _ state: DownloadState, _ bytes: UInt64 = 0, of total: UInt64? = nil, episode: UInt32? = nil) -> DownloadView {
    .with {
        $0.key = "u1/p1\n\(title)\n\(episode ?? 0)"
        $0.title = title
        $0.state = state
        $0.bytes = bytes
        if let total { $0.totalBytes = total }
        if let episode { $0.episode = .with { $0.season = 1; $0.episode = episode } }
        $0.card = .with { $0.name = title == series ? "Harbour" : "The Vault"; if let episode { $0.episodeName = "Part \(episode)" } }
    }
}

/// The page of downloads, the button on a title and the arrow on an episode: what each draws of a
/// list the core keeps, and what it asks of the core.
@MainActor
final class SavedPageTests: XCTestCase {
    private let phone = CGSize(width: 393, height: 852)
    private let room = Room()

    private func made(_ items: [DownloadView]) -> (NoShell, Seen) {
        let (shell, seen) = homeSeen()
        shell.downloads = room
        seen.downloads = .with { $0.items = items; $0.wifiOnly = true }
        return (shell, seen)
    }

    private var spoken: [String: String] { BuiltInWords.of("en") }
    private func plain(_ text: String) -> String { text.filter { !"\u{2068}\u{2069}".contains($0) } }

    func testEveryStateSaysWhatItIs() {
        let words = spoken
        let of: (DownloadState) -> String = { self.plain(kept(film, $0, 300_000_000, of: 1_200_000_000).stateWords(words)) }
        XCTAssertEqual(of(.queued), words["downloads.queued"])
        XCTAssertEqual(of(.running), "300 MB of 1.2 GB")
        XCTAssertEqual(of(.paused), "Paused · 300 MB of 1.2 GB")
        XCTAssertEqual(of(.waitingWifi), words["downloads.waiting_wifi"])
        XCTAssertEqual(of(.waitingConnection), words["downloads.waiting_connection"])
        XCTAssertEqual(of(.noRoom), words["downloads.no_room"])
        XCTAssertEqual(of(.failed), words["player.download_failed"])
        XCTAssertEqual(of(.expired), words["downloads.expired"])
        XCTAssertEqual(of(.done), "1.2 GB")
        // A size nobody has said yet is not guessed at.
        XCTAssertEqual(kept(film, .running, 300).stateWords(words), words["player.downloading"])
        XCTAssertNil(kept(film, .running, 300).share)
    }

    func testARowSaysItsNameAndItsStateAndTheMarkIsAButtonOfItsOwn() {
        let (shell, _) = made([])
        let item = kept(film, .paused, 300_000_000, of: 1_200_000_000)
        let found = heard(SavedRow(shell: shell, held: [item], words: spoken, isSeries: false, picked: nil, mark: {}, open: {}), size: phone)
        XCTAssertEqual(silent(found), [])
        XCTAssertEqual(assetNames(found), [])
        XCTAssertTrue(words(found).contains { $0.contains("The Vault") && $0.contains("Paused") }, "\(words(found))")
        XCTAssertTrue(words(found).contains { $0.contains(spoken["say.more_options"]!) }, "\(words(found))")
    }

    func testASeriesIsOneRowThatSaysWhatItsUnfinishedEpisodeIsDoing() {
        let (shell, _) = made([])
        let held = [kept(series, .done, 500_000_000, of: 500_000_000, episode: 1), kept(series, .running, 100_000_000, of: 400_000_000, episode: 2)]
        let found = heard(SavedRow(shell: shell, held: held, words: spoken, isSeries: true, picked: nil, mark: {}, open: {}), size: phone)
        XCTAssertTrue(words(found).map(plain).contains { $0.contains("Harbour") && $0.contains("2 episodes") && $0.contains("100 MB of 400 MB") }, "\(words(found))")
    }

    func testAnEmptyPageSaysSoAndLeadsSomewhere() {
        let (shell, seen) = made([])
        let place = Place()
        let found = heard(SavedPage(shell: shell, seen: seen).environment(place), size: phone)
        XCTAssertTrue(words(found).contains(spoken["downloads.empty"]!), "\(words(found))")
        XCTAssertTrue(words(found).contains(phoneWords["downloads.find"]!))
        XCTAssertFalse(words(found).contains(spoken["profiles.edit"]!), "there is nothing to choose")
        XCTAssertEqual(silent(found), [])
    }

    /// Without a server there are no words from it and no menu, and what is kept still plays.
    func testWithNothingFromTheServerThePageStillSpeaks() {
        let (shell, seen) = made([kept(film, .done, 9, of: 9)])
        seen.words = [:]
        seen.nav = []
        let found = heard(SavedPage(shell: shell, seen: seen, offline: true).environment(Place()), size: phone)
        XCTAssertTrue(words(found).contains(spoken["downloads.title"]!), "\(words(found))")
        XCTAssertTrue(words(found).contains(spoken["downloads.offline"]!))
        XCTAssertEqual(silent(found), [])
    }

    /// The page lies over the one that opened it. Until 2026-12-30 a screen reader still stopped on
    /// the tiles under it.
    func testThePageUnderDownloadsIsOutOfReach() {
        let (shell, seen) = made([kept(film, .done, 9, of: 9)])
        seen.route = RouteTarget(screen: .mine, target: .screen)
        seen.screen = Screen(name: .mine, sections: [], ttlS: 60)
        let place = Place()
        let before = heard(Phone(shell: shell, place: place), size: phone, settle: 0.6)
        XCTAssertTrue(words(before).contains { $0.contains("Ibrahim") }, "\(words(before))")
        place.openSaved()
        let found = heard(Phone(shell: shell, place: place), size: phone, settle: 0.6)
        XCTAssertTrue(words(found).contains(spoken["common.back"]!), "\(words(found))")
        XCTAssertFalse(words(found).contains { $0.contains("Ibrahim") }, "\(words(found))")
    }

    func testAFilmIsAskedForWithWhatThePageShowsOfIt() {
        let (shell, seen) = made([])
        let data = TitleDetail(name: "The Vault", runtimeMin: 118, title: film)
        let found = heard(SaveButton(shell: shell, seen: seen, data: data).environment(Place()), size: phone)
        XCTAssertEqual(words(found), [phoneWords["player.download"]!])
        shell.keep(.add, film, nil, cardOf(data, nil))
        guard let asked = shell.acted.last?.download else { return XCTFail("nothing was asked of the core") }
        XCTAssertEqual(asked.op, .add)
        XCTAssertEqual(asked.title, film)
        XCTAssertEqual(asked.card.name, "The Vault")
        XCTAssertEqual(asked.card.runtimeMin, 118)
        XCTAssertFalse(asked.hasEpisode)
    }

    func testAnEpisodesArrowNamesItAndSaysHowItIsDoing() {
        let (shell, seen) = made([kept(series, .running, 100_000_000, of: 400_000_000, episode: 2)])
        let data = TitleDetail(name: "Harbour", title: series)
        for (number, state) in [(1, ""), (2, "100 MB of 400 MB")] {
            let found = heard(SaveArrow(shell: shell, seen: seen, data: data, season: 1, episode: Episode(name: "Part", number: number)).environment(Place()), size: phone)
            let one = found.first { $0.label.contains("S1:E\(number)") }
            XCTAssertNotNil(one, "\(words(found))")
            XCTAssertEqual(one.map { plain($0.value) }, state)
        }
    }

    /// The episodes over the player say how long each runs and can keep one here, as the title page does.
    func testTheEpisodesOverThePlayerSayTheirLengthAndCanBeKept() throws {
        for offered in [true, false] {
            let (shell, seen) = made([])
            shell.answers["/v1/titles/tv/9/seasons/1"] = try Season.with {
                $0.episodes = [Episode(name: "Part", number: 1), Episode(name: "Whole", number: 2)]
                $0.episodes[0].runtimeMin = 43
                $0.episodes[1].runtimeMin = 42
            }.serializedData()
            if offered { shell.answers["/v1/titles/tv/9/download"] = try DownloadOffer.with { $0.totalBytes = 9 }.serializedData() }
            var data = TitleDetail(name: "Harbour", title: try TitleKey("tv:9"))
            data.seasons = [SeasonSummary.with { $0.number = 1; $0.episodeCount = 2 }]
            let panel = EpisodesPanel(shell: shell, seen: seen, detail: data, playing: EpisodeRef(episode: 1, season: 1)) { _ in }
            let found = heard(panel.environment(Place()), size: CGSize(width: 852, height: 393), settle: 0.6)
            let said = words(found).map(plain)
            for length in ["43m", "42m"] {
                XCTAssertTrue(said.contains { $0.contains(length) }, "\(said)")
            }
            XCTAssertEqual(said.contains { $0.contains("S1:E2") }, offered, "\(said)")
        }
    }

    func testOnlyTheServerSaysWhatMayBeKept() async throws {
        let (shell, seen) = made([])
        var may = await canSave(shell, seen, film)
        XCTAssertFalse(may, "no answer is not leave")
        shell.answers["/v1/titles/movie/7/download"] = try DownloadOffer().serializedData()
        may = await canSave(shell, seen, film)
        XCTAssertFalse(may)
        shell.answers["/v1/titles/movie/7/download"] = try DownloadOffer.with { $0.totalBytes = 9 }.serializedData()
        may = await canSave(shell, seen, film)
        XCTAssertTrue(may)
        shell.downloads = nil
        may = await canSave(shell, seen, film)
        XCTAssertFalse(may, "an app with nowhere to keep a file offers none")
    }

    func testAFileThatWillNotPlayIsSaidOnThePage() async {
        let (shell, _) = made([])
        room.plays = false
        let place = Place()
        await place.open(shell, kept(film, .done, 9, of: 9))
        XCTAssertTrue(place.didNotOpen)
        XCTAssertTrue(place.savedOpen, "the word for it stands on the page of downloads")
        room.plays = true
        await place.open(shell, kept(film, .done, 9, of: 9))
        XCTAssertFalse(place.didNotOpen)
    }
}

private let bytes = Data((0..<300_000).map { UInt8(truncatingIfNeeded: $0 &* 7) })

private func file(_ data: Data = bytes, ends: UInt64 = 2_000, wifiOnly: Bool = false, url: String = "https://media.example/film.mp4") -> TransferFile {
    .with {
        $0.url = url
        $0.totalBytes = UInt64(data.count)
        $0.sha256 = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
        $0.expiresAtMs = ends
        $0.wifiOnly = wifiOnly
    }
}

/// The files themselves: only the promised bytes count, and only until their end.
final class KeptFilesTests: XCTestCase {
    private var folder: URL!
    private var now: Int64 = 1_000
    private var free: Int64 = 10 << 30

    override func setUpWithError() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    private func made() -> KeptFiles {
        KeptFiles(folder: folder, now: { self.now }, room: { (self.free, 64 << 30) })
    }

    private func came(_ files: KeptFiles, _ data: Data = bytes) throws -> URL {
        let part = files.landing("k")
        try data.write(to: part)
        return part
    }

    func testOnlyThePromisedBytesAreKept() throws {
        let files = made()
        let order = KeptFiles.Order("k", file())
        var other = bytes
        other[9] ^= 1
        XCTAssertEqual(files.take(try came(files, other), order), .failed)
        XCTAssertNil(files.ready("k"))
        XCTAssertEqual(files.take(try came(files), order), .done)
        XCTAssertEqual(try Data(contentsOf: XCTUnwrap(files.ready("k"))), bytes)
        XCTAssertEqual(made().wholes().map(\.key), ["k"], "it is still there for the next run")
    }

    func testAFileIsNotPlayedPastItsEndUntilItIsGivenAnother() throws {
        let files = made()
        XCTAssertEqual(files.take(try came(files), KeptFiles.Order("k", file())), .done)
        now = 2_000
        XCTAssertNil(files.ready("k"))
        XCTAssertTrue(files.renew(KeptFiles.Order("k", file(ends: 5_000))))
        XCTAssertNotNil(files.ready("k"))
        XCTAssertFalse(files.renew(KeptFiles.Order("k", file(Data([1, 2])))), "another film is not this one")
    }

    func testAFileChangedOnTheDeviceIsNotPlayed() throws {
        let files = made()
        XCTAssertEqual(files.take(try came(files), KeptFiles.Order("k", file())), .done)
        let place = try XCTUnwrap(files.ready("k"))
        try Data(repeating: 0, count: bytes.count).write(to: place)
        XCTAssertNil(files.ready("k"))
        XCTAssertNil(made().ready("k"))
    }

    func testWhatCannotBeTakenIsRefusedBeforeAnythingMoves() {
        let files = made()
        XCTAssertNil(files.refusal(KeptFiles.Order("k", file())))
        XCTAssertEqual(files.refusal(KeptFiles.Order("k", file(url: "http://media.example/film.mp4"))), .failed)
        XCTAssertEqual(files.refusal(KeptFiles.Order("k", file(ends: 1_000))), .stale)
        free = KeptFiles.keepFree + 10
        XCTAssertEqual(files.refusal(KeptFiles.Order("k", file())), .noRoom)
    }

    func testAFileLongPastItsEndIsClearedAway() throws {
        let files = made()
        XCTAssertEqual(files.take(try came(files), KeptFiles.Order("k", file())), .done)
        now = 2_000 + KeptFiles.staleMs
        XCTAssertEqual(files.wholes(), [])
        XCTAssertEqual(files.used(), 0)
    }
}

/// A server for one test, answered inside the process.
private final class Answers: URLProtocol, @unchecked Sendable {
    nonisolated(unsafe) static var next: [(Int, Data)] = []
    nonisolated(unsafe) static var asked = 0
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        Self.asked += 1
        let (status, body) = Self.next.count > 1 ? Self.next.removeFirst() : Self.next[0]
        let head = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: "HTTP/1.1", headerFields: ["Content-Length": "\(body.count)"])!
        client?.urlProtocol(self, didReceive: head, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: body)
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}
}

private final class HeldDownload: URLProtocol, @unchecked Sendable {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {}
    override func stopLoading() {}
}

/// The line of transfers against a server that answers what the test says.
final class BackgroundDownloadsTests: XCTestCase {
    private var folder: URL!

    override func setUpWithError() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        Answers.asked = 0
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    /// Starts one file and returns what the port said of it up to its end.
    private func run(_ answers: [(Int, Data)], _ order: TransferFile, key: String = "k", reach: BackgroundDownloads.Reach = .free, until last: Set<TransferState> = [.done, .failed, .stale, .noRoom]) -> ([TransferState], Int64?, BackgroundDownloads) {
        Answers.next = answers
        let port = BackgroundDownloads(files: KeptFiles(folder: folder, now: { 1_000 }, room: { (10 << 30, 64 << 30) })) { _ in
            let made = URLSessionConfiguration.ephemeral
            made.protocolClasses = [Answers.self]
            return made
        }
        port.reached(reach)
        let end = expectation(description: "an end")
        nonisolated(unsafe) var said: [TransferState] = []
        nonisolated(unsafe) var size: Int64?
        nonisolated(unsafe) var finished = false
        port.listen { whose, state, bytes in
            // A file an earlier run in the same folder brought home is told too, and is not this one.
            guard !finished, whose == key else { return }
            said.append(state)
            size = bytes
            if last.contains(state) {
                finished = true
                end.fulfill()
            }
        }
        port.start(key, order)
        wait(for: [end], timeout: 10)
        return (said, size, port)
    }

    func testAFileComesWholeAndPlaysWithNoServer() async {
        let (said, size, port) = run([(200, bytes)], file())
        XCTAssertEqual(said.last, .done)
        XCTAssertEqual(size, Int64(bytes.count))
        let ready = await port.ready("k")
        XCTAssertNotNil(ready)
        let used = await port.storage().used
        XCTAssertGreaterThanOrEqual(used, Int64(bytes.count))
        port.remove("k")
        let gone = await port.ready("k")
        XCTAssertNil(gone)
    }

    func testAServerInTroubleIsAskedAgainAFewTimes() {
        XCTAssertEqual(run([(503, Data()), (200, bytes)], file()).0.last, .done)
        XCTAssertEqual(Answers.asked, 2)
        Answers.asked = 0
        XCTAssertEqual(run([(503, Data())], file(ends: 3_000)).0.last, .done, "the whole file is still here")
    }

    func testAGrantThatIsOverIsStaleAndOtherBytesFail() {
        XCTAssertEqual(run([(403, Data())], file()).0.last, .stale)
        XCTAssertEqual(run([(404, Data())], file()).0.last, .failed)
        XCTAssertEqual(run([(200, Data(bytes.dropLast()))], file()).0.last, .failed)
        XCTAssertEqual(run([(503, Data())], file()).0.last, .failed)
    }

    func testWhatAFileWaitsForIsSaid() {
        XCTAssertEqual(run([(200, bytes)], file(wifiOnly: true), key: "k1", reach: .metered, until: [.waitingWifi]).0, [.waitingWifi])
        XCTAssertEqual(run([(200, bytes)], file(), key: "k2", reach: .none, until: [.waitingConnection]).0, [.waitingConnection])
    }

    func testResumeSurvivesDelayedPauseCancellation() async {
        nonisolated(unsafe) var finishPause: (@Sendable (Data?) -> Void)?
        let port = BackgroundDownloads(
            files: KeptFiles(folder: folder, now: { 1_000 }, room: { (10 << 30, 64 << 30) }),
            cancel: { task, done in
                task.cancel()
                finishPause = done
            }
        ) { _ in
            let made = URLSessionConfiguration.ephemeral
            made.protocolClasses = [HeldDownload.self]
            return made
        }
        let started = expectation(description: "initial transfer awaits Wi-Fi")
        let resumed = expectation(description: "replacement sees the connection change")
        port.reached(.metered)
        port.listen { _, state, _ in
            if state == .waitingWifi { started.fulfill() }
            if state == .waitingConnection { resumed.fulfill() }
        }
        port.start("k", file(wifiOnly: true))
        await fulfillment(of: [started], timeout: 2)
        port.pause("k")
        port.reached(.free)
        port.start("k", file(wifiOnly: true))
        _ = await port.ready("k")
        XCTAssertNotNil(finishPause)
        finishPause?(nil)
        port.reached(.none)
        await fulfillment(of: [resumed], timeout: 2)
        port.remove("k")
    }
}
#endif
