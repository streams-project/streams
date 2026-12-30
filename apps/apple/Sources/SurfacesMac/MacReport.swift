import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftUI

/// What a report is about: a title's own page, or what is playing in the player.
enum MacReportAbout {
    case title(TitleKey)
    case play(PlayView?, positionMs: Int64)
}

/// What went wrong with a title, as the viewer says it: the website's four kinds, its words for them
/// and the codes the server keeps (`apps/web/src/surfaces/report.rs`).
enum MacTroubleKind: String, CaseIterable {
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

    /// The report about a title. It names no profile and no account.
    func report(about title: TitleKey) -> Report {
        report(about: .title(title))
    }

    /// The report about a title or what is playing, matching the website's detail format.
    func report(about subject: MacReportAbout) -> Report {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
        return Report.with {
            $0.code = rawValue
            $0.build = "mac \(version)"
            switch subject {
            case .title(let title):
                $0.detail = "title=\(title.rawValue) surface=title"
            case .play(let play, let positionMs):
                if let play, play.hasTitle {
                    let episode = play.hasEpisode ? " episode=\(play.episode.season)x\(play.episode.episode)" : ""
                    $0.detail = "title=\(play.title.rawValue)\(episode) at_ms=\(max(0, positionMs)) state=\(play.state.word)"
                }
            }
        }
    }

    /// The server keeps reports from members only, and the flag waits for its own words.
    @MainActor static func offered(_ seen: Seen) -> Bool {
        !seen.profiles.isEmpty && seen.words[heading] != nil && seen.words[sent] != nil
    }
}

/// The card over a title's page or the player that says something is wrong with it.
struct MacReportCard: SwiftUI.View {
    enum Stands { case asking, sending, failed, sent }

    let shell: Shell
    let seen: Seen
    let about: MacReportAbout
    let shut: () -> Void

    @State private var kind = MacTroubleKind.playback
    @State var stands = Stands.asking

    init(shell: Shell, seen: Seen, about: MacReportAbout, shut: @escaping () -> Void) {
        self.shell = shell
        self.seen = seen
        self.about = about
        self.shut = shut
    }

    init(shell: Shell, seen: Seen, title: TitleKey, shut: @escaping () -> Void) {
        self.init(shell: shell, seen: seen, about: .title(title), shut: shut)
    }

    var body: some SwiftUI.View {
        MacCardOver {
            Text(seen.say(MacTroubleKind.heading))
                .line(24, 600, high: 36)
                .foregroundStyle(.white)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
            if stands == .sent {
                Text(seen.say(MacTroubleKind.sent))
                    .line(16, high: 24)
                    .foregroundStyle(.white.opacity(MacAccount.soft))
                    .fixedSize(horizontal: false, vertical: true)
                MacWideButton(word: seen.say("common.done"), solid: true, act: shut)
                    .keyboardShortcut(.escape, modifiers: [])
                    .accessibilityIdentifier("report.done")
            } else {
                MacCard {
                    ForEach(MacTroubleKind.allCases, id: \.self) { one in
                        MacAccountRow(name: seen.say(one.word), end: one == kind ? .chosen : .nothing, pick: true) { kind = one }
                            .parted(one != .playback)
                    }
                }
                if stands == .failed { MacTrouble(words: seen.say("problem-failed"), over: 0) }
                HStack(spacing: 12) {
                    MacWideButton(word: seen.say("common.done"), solid: true, act: send)
                        .disabled(stands == .sending)
                        .accessibilityIdentifier("report.send")
                    MacWideButton(word: seen.say("common.cancel"), act: shut)
                        .keyboardShortcut(.escape, modifiers: [])
                }
            }
        }
    }

    private func send() {
        guard stands != .sending, let body = try? kind.report(about: about).serializedData() else { return }
        stands = .sending
        Task {
            let (status, _) = await shell.sendStatus("POST", "/v1/reports", body)
            stands = (200..<300).contains(status) ? .sent : .failed
        }
    }
}
