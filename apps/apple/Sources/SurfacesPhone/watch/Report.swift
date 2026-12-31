import Contract
import Foundation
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
            $0.build = "ios \(version)"
            $0.detail = "title=\(play.title.rawValue)\(episode) at_ms=\(max(0, atMs)) state=\(play.state.word)"
        }
    }

    /// The server keeps reports from members only, and the flag waits for its own words.
    @MainActor static func offered(_ seen: Seen) -> Bool {
        !seen.profiles.isEmpty && !seen.say(heading).isEmpty && !seen.say(sent).isEmpty
    }
}

/// The page over the film that says something is wrong with it.
struct ReportPanel: View {
    private enum Stands { case asking, sending, failed, sent }

    let shell: Shell
    let seen: Seen
    let close: () -> Void

    @State private var kind = Trouble.playback
    @State private var stands = Stands.asking

    var body: some View {
        OverFilm(closeSays: seen.say("say.close"), rtl: seen.rtl, close: close) {
            ScrollView(showsIndicators: false) {
                VStack(alignment: .leading, spacing: 0) {
                    TrackHead(word: seen.say(Trouble.heading))
                    if stands == .sent {
                        Text(seen.say(Trouble.sent)).brand(17, 400).foregroundStyle(.white).padding(.vertical, 12)
                        answer(seen.say("common.done"), solid: true, act: close)
                    } else {
                        ForEach(Trouble.allCases, id: \.self) { one in
                            TrackLine(title: seen.say(one.word), chosen: one == kind, chosenWord: seen.say("say.chosen")) { kind = one }
                        }
                        if stands == .failed {
                            Text(seen.say("problem-failed")).brand(15, 500).foregroundStyle(Join).padding(.vertical, 8)
                        }
                        HStack(spacing: 12) {
                            answer(seen.say("common.done"), solid: true, act: send)
                            answer(seen.say("common.cancel"), solid: false, act: close)
                        }
                        .padding(.top, 16)
                    }
                }
                .frame(maxWidth: 420, alignment: .leading)
                .padding(.horizontal, 24)
                .padding(.top, 56)
                .padding(.bottom, 32)
            }
            .scrollBounceBehavior(.basedOnSize)
        }
    }

    private func answer(_ word: String, solid: Bool, act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Text(word)
                .brand(16, 700)
                .foregroundStyle(solid ? Back : .white)
                .padding(.horizontal, 22)
                .frame(minHeight: 44)
                .background(solid ? Color.white : Color.white.opacity(0.16), in: RoundedRectangle(cornerRadius: min(Corner.button, 20)))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }

    private func send() {
        guard stands != .sending, let play = seen.play,
              let body: Data = try? kind.report(of: play, atMs: seen.positionMs).serializedBytes()
        else { return }
        stands = .sending
        Task {
            let (status, _) = await shell.sendStatus("POST", "/v1/reports", body)
            stands = (200..<300).contains(status) ? .sent : .failed
        }
    }
}
