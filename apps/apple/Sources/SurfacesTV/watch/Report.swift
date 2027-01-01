import Contract
import Foundation
import Observation
import Ports
import SurfacesShared
import SwiftUI

/// What a viewer says went wrong with what is playing: the website's four kinds, its words for them
/// and the codes the server keeps (`apps/web/src/surfaces/report.rs`).
enum Trouble: String, CaseIterable {
    case playback = "viewer_playback"
    case sound = "viewer_audio"
    case subtitles = "viewer_subtitles"
    case other = "viewer_other"

    static let heading = "report.problem"
    static let sent = "report.sent"

    var word: String {
        switch self {
        case .playback: "settings.playback"
        case .sound: "player.audio"
        case .subtitles: "player.subtitles"
        case .other: "player.other"
        }
    }

    /// What the player knows at that moment. It names no profile and no account.
    func report(of play: PlayView, atMs: Int64) -> Report {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
        let episode = play.hasEpisode ? " episode=\(play.episode.season)x\(play.episode.episode)" : ""
        return Report.with {
            $0.code = rawValue
            $0.build = "tvos \(version)"
            $0.detail = "title=\(play.title.rawValue)\(episode) at_ms=\(max(0, atMs)) state=\(play.state.word)"
        }
    }

    /// The server keeps reports from members only, and the flag waits for its own words.
    @MainActor static func offered(_ seen: Seen) -> Bool {
        !seen.profiles.isEmpty && !seen.say(heading).isEmpty && !seen.say(sent).isEmpty
    }
}

/// The report over a film: which kind the remote is on, and how sending it went. Ok on a kind sends it.
@Observable
@MainActor
final class ReportState {
    enum Stands { case choosing, sending, sent, failed }

    var open = false
    private(set) var at = 0
    private(set) var stands = Stands.choosing
    /// Which opening or sending an answer belongs to: one that comes late says nothing.
    @ObservationIgnored private var turn = 0

    func show() {
        at = 0
        stands = .choosing
        turn += 1
        open = true
    }

    func press(_ word: Word, send: (Trouble, @escaping (Bool) -> Void) -> Void) {
        if word == .back {
            open = false
            return
        }
        switch stands {
        case .sent: if word == .ok { open = false }
        case .sending: break
        case .choosing, .failed:
            switch word {
            case .up: at = max(0, at - 1)
            case .down: at = min(Trouble.allCases.count - 1, at + 1)
            case .ok:
                stands = .sending
                turn += 1
                let mine = turn
                send(Trouble.allCases[at]) { [weak self] good in
                    guard let self, open, mine == turn else { return }
                    stands = good ? .sent : .failed
                }
            default: break
            }
        }
    }

    func saying(_ seen: Seen) -> String {
        switch stands {
        case .sent: seen.say(Trouble.sent)
        case .failed: sayBoth(seen.say("problem-failed"), seen.say(Trouble.allCases[at].word))
        case .choosing, .sending: seen.say(Trouble.allCases[at].word)
        }
    }
}

struct ReportPanel: View {
    let state: ReportState
    let seen: Seen

    var body: some View {
        ZStack {
            Color.black.opacity(0.8)
            VStack(alignment: .leading, spacing: 8.ref) {
                Text(seen.say(Trouble.heading))
                    .brand(34, 700).foregroundStyle(.white)
                    .padding(.horizontal, 24.ref)
                    .accessibilityAddTraits(.isHeader)
                if state.stands == .sent {
                    line(seen.say(Trouble.sent), on: false)
                } else {
                    ForEach(Array(Trouble.allCases.enumerated()), id: \.offset) { index, kind in
                        line(seen.say(kind.word), on: index == state.at)
                    }
                    if state.stands == .failed { line(seen.say("problem-failed"), on: false) }
                }
            }
            .padding(44.ref)
            .frame(width: 760.ref, alignment: .leading)
            .background(Plate.opacity(0.96), in: shapeOf(Round.panel))
            .overlay(shapeOf(Round.panel).stroke(Color.white.opacity(0.14), lineWidth: 2.ref))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func line(_ text: String, on: Bool) -> some View {
        Text(text)
            .brand(30, on ? 700 : 400)
            .foregroundStyle(on ? Back : .white)
            .padding(.horizontal, 24.ref)
            .padding(.vertical, 12.ref)
            .frame(maxWidth: .infinity, minHeight: 64.ref, alignment: .leading)
            .background(on ? Color.white : .clear, in: shapeOf(Round.field))
            .spoken(text, on: on)
    }
}
