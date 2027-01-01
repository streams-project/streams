import Contract
import Ports
import SwiftUI
import UIKit

private let shownFor = 3.0
private let seekStep: Int64 = 10_000
/// How long the bar waits for the next press before it seeks, and for the picture to catch up.
private let seekSettle = 0.35
private let seekCatchUp = 1.5
/// How long the end waits, so the next episode can start before the page goes back.
private let endedWait = 0.8
/// How far subtitles rise, as a share of the picture's height.
private let wordsLow: Float = 0
private let wordsHigh: Float = 0.2

private enum Reach { case top, rate, bar, tracks }
private enum Control { case back, restart, next, episodes, report }

private let shade = LinearGradient(
    stops: [
        .init(color: .black.opacity(0.55), location: 0),
        .init(color: .clear, location: 0.3),
        .init(color: .clear, location: 0.6),
        .init(color: .black.opacity(0.7), location: 1),
    ],
    startPoint: .top, endPoint: .bottom
)

private struct RateChoice {
    let rating: Rating
    let word: String
    let icon: String
}

private let rateChoices = [
    RateChoice(rating: .down, word: "player.down", icon: "icon_thumb_down"),
    RateChoice(rating: .up, word: "player.up", icon: "icon_thumb_up"),
    RateChoice(rating: .love, word: "player.love", icon: "icon_love"),
]

private func clock(_ ms: Int64) -> String {
    let seconds = max(0, ms / 1000)
    if seconds >= 3600 { return number(String(format: "%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60)) }
    return number(String(format: "%d:%02d", seconds / 60 % 60, seconds % 60))
}

/// The picture of what plays, from the player port.
private struct Picture: UIViewRepresentable {
    let shell: Shell

    func makeUIView(context: Context) -> UIView {
        shell.player.picture(context) as? UIView ?? UIView()
    }

    func updateUIView(_ view: UIView, context: Context) {}
}

/// What a control at the top of the picture is called, in the viewer's language.
@MainActor
private func controlWord(_ control: Control, _ seen: Seen) -> String {
    switch control {
    case .back: return seen.say("player.back")
    case .restart: return seen.say("player.restart")
    case .next: return seen.say("player.next")
    case .episodes: return seen.say("title.episodes")
    case .report: return seen.say(Trouble.heading)
    }
}

private struct TopIcons: View {
    let controls: [Control]
    let focus: Int
    let seen: Seen

    var body: some View {
        ZStack(alignment: .topLeading) {
            ForEach(Array(controls.enumerated()), id: \.offset) { index, control in
                let on = index == focus
                let x = CGFloat(120 + index * 124)
                let label = controlWord(control, seen)
                let iconName: String = switch control {
                case .back: "icon_back"
                case .restart: "icon_restart"
                case .next: "icon_next"
                case .episodes: "icon_episodes"
                case .report: "icon_report"
                }
                Circle()
                    .fill(on ? Color.white : .clear)
                    .frame(width: 72.ref, height: 72.ref)
                    .overlay(Icon(iconName, 46, tint: on ? Back : .white))
                    .offset(x: x.ref, y: 112.ref)
                    // The word under the icon is drawn only for the one in focus, so two of the
                    // three are pictures with nothing beside them at any moment: each is given its
                    // own word instead of gathering one that may not be there.
                    .spoken(label, on: on)
                if on {
                    // The word for the control above, drawn once it is in focus. The control says
                    // it already, so a reader that stopped here would say it twice.
                    Text(label)
                        .brand(28).foregroundStyle(.white).multilineTextAlignment(.center)
                        .frame(width: 252.ref)
                        .offset(x: (x - 90).ref, y: 202.ref)
                        .decoration()
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

private struct RatePills: View {
    let focus: Int
    let chosen: Rating?
    let seen: Seen

    var body: some View {
        ZStack(alignment: .topLeading) {
            HStack(spacing: 22.ref) {
                ForEach(Array(rateChoices.enumerated()), id: \.offset) { index, rate in
                    let on = index == focus
                    let ink = on ? Back : Color.white
                    HStack(spacing: 12.ref) {
                        Icon(rate.icon, 34, tint: ink)
                        Text(seen.say(rate.word)).brand(28, 700).foregroundStyle(ink)
                    }
                    .padding(.horizontal, 22.ref)
                    .frame(height: 62.ref)
                    .background(on ? Color.white : Color.white.opacity(chosen == rate.rating ? 0.4 : 0.2), in: Capsule())
                    // Each pill draws its own word, so it gathers it and the thumb beside it is
                    // decoration. Three plates are drawn and they mean two different things: white
                    // is where the remote is, half lit is the rating already given. A person
                    // listening sees neither.
                    .saysItsWords(state: chosen == rate.rating ? seen.say("say.chosen") : "")
                    .accessibilityAddTraits(on ? [.isSelected] : [])
                }
            }
            .offset(x: 122.ref, y: 596.ref)
            Text(seen.say("player.hint")).brand(28).foregroundStyle(.white).offset(x: 122.ref, y: 694.ref)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// The bar: one control, named by what Ok does to it and valued by where the film is.
///
/// This is the one part of the player a person listening cannot read any other way. The two clocks
/// are drawn as text and a reader could stop on each, but it would then read "12:30" and "1:45:00"
/// as two unrelated numbers with the bar between them saying nothing at all, and the bar is where
/// the whole of the information is. So the four pieces are one node: its name is play or pause,
/// because that is what pressing it does, and its value is how far through the film it is, from
/// `say.position`.
/// Internal rather than private so a test can host one: the player draws itself from a live `Play`
/// state no test process has, so the bar is read as the part it is.
struct Bar: View {
    let seen: Seen
    let at: Int64
    let playing: Bool
    let on: Bool
    /// A live stream has no length: the line is whole and says so instead of the time it is at (`Watch.kt`, `Bar`).
    var live = false

    var body: some View {
        let done = seen.lengthMs > 0 ? min(max(Double(at) / Double(seen.lengthMs), 0), 1) : 0
        let where_ = seen.lengthMs > 0
            ? seen.say("say.position").fill("at", clock(at)).fill("length", clock(seen.lengthMs))
            : clock(at)
        ZStack(alignment: .topLeading) {
            Circle()
                .fill(on ? Color.white : .clear)
                .frame(width: 78.ref, height: 78.ref)
                .overlay(Icon(playing ? "icon_pause" : "icon_play", 48, tint: on ? Back : .white))
                .offset(x: 262.ref, y: 874.ref)
            if live {
                HStack(spacing: 10.ref) {
                    Circle().fill(Join).frame(width: 12.ref, height: 12.ref)
                    Text(seen.say("player.live")).brand(24, 800).foregroundStyle(.white).lineLimit(1).fixedSize()
                }
                .padding(.horizontal, 14.ref)
                .padding(.vertical, 6.ref)
                .background(Join.opacity(0.25), in: shapeOf(Round.chip))
                .overlay(shapeOf(Round.chip).stroke(Join, lineWidth: 2.ref))
                .offset(x: 356.ref, y: 888.ref)
                Capsule().fill(Join).frame(width: 1036.ref, height: 6.ref).offset(x: 492.ref, y: 910.ref)
                if at > 0 {
                    Text(clock(at)).brand(30).foregroundStyle(.white).lineLimit(1).fixedSize().offset(x: 1548.ref, y: 894.ref)
                }
            } else {
                // Wide enough for an hour and more (1:23:05) on one line, as Watch.kt draws it.
                Text(clock(at)).brand(30).foregroundStyle(.white).lineLimit(1).fixedSize()
                    .frame(width: 120.ref, alignment: .trailing)
                    .offset(x: 344.ref, y: 894.ref)
                ZStack(alignment: .leading) {
                    Capsule().fill(Color.white.opacity(0.4))
                    Capsule().fill(Accent).frame(width: (1052 * done).ref)
                }
                .frame(width: 1052.ref, height: 6.ref)
                .offset(x: 476.ref, y: 910.ref)
                Text(clock(seen.lengthMs)).brand(30).foregroundStyle(.white).lineLimit(1).fixedSize().offset(x: 1548.ref, y: 894.ref)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .spoken(seen.say(playing ? "say.pause" : "common.play"), on: on)
        .accessibilityValue(where_)
    }
}

/// The picture, and the controls that rise over it when the viewer reaches for the remote.
public struct Watch: View {
    let shell: Shell
    let seen: Seen
    @State private var awake = 1
    @State private var shown = true
    @State private var zone = Reach.bar
    @State private var top = 0
    @State private var rate = 1
    @State private var detail: TitleDetail?
    @State private var rated: Rating?
    @State private var stay = 0
    /// Try Again first, and first again at every new failure.
    @State private var failedAt = FailedChoice.tryAgain
    @State private var track = 0
    @State private var aim: Int64?
    @State private var panel = TrackPanelState()
    @State private var report = ReportState()
    /// The episodes over the film, which waits for them.
    @State private var browsing = false
    @State private var waited = false
    @State private var kept: ProfileSettings?

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        let play = seen.play
        let paused = play?.state == .paused
        let failed = play?.state == .failed
        let asking = play?.stillAsking == true
        let sideTracks = coreSidecarTracks(for: play)
        let choices = choicesOf(seen, sideTracks)
        let live = isLiveStream(seen)
        let part = live ? nil : seen.windowNow([.intro, .recap])
        let next = play.flatMap { $0.hasNextEpisode ? $0.nextEpisode : nil }
        let closing = next != nil && !live ? seen.windowNow([.credits]) : nil
        let age = seen.windowNow([.ageCard])?.text
        var controls: [Control] = [.back]
        if !live { controls.append(.restart) }
        if !live && next != nil { controls.append(.next) }
        if !live && play?.hasEpisode == true && !(detail?.seasons ?? []).isEmpty { controls.append(.episodes) }
        if Trouble.offered(seen) { controls.append(.report) }

        func toggle() { shell.act(paused ? .unpause(ActionUnpause()) : .pause(ActionPause())) }

        /// Presses add up from where the last one aimed, as the position only moves once a second.
        func seek(_ by: Int64) {
            guard let to = seekAim(from: aim ?? seen.positionMs, by: by, length: seen.lengthMs, live: live) else { return }
            aim = to
        }

        func goNext() {
            guard let episode = next, let play else { return }
            shell.swap(Address.watch + play.title.rawValue.replacingOccurrences(of: ":", with: "/") + "/\(episode.season)/\(episode.episode)")
        }

        func leave() {
            shell.act(.stop(ActionStop()))
            shell.back()
        }

        func browse() {
            waited = !paused
            if waited { shell.act(.pause(ActionPause())) }
            browsing = true
        }

        func stopBrowsing() {
            browsing = false
            if waited { shell.act(.unpause(ActionUnpause())) }
            awake += 1
        }

        func chooseLine(_ line: Track?) {
            shell.act(.selectText(ActionSelectText(track: line?.id)))
        }

        func choose(_ choice: Choice) {
            if choice.speed {
                panel.showSpeed(seen)
                return
            }
            if choice.nextSubtitle {
                shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                return
            }
            if choice.other {
                panel.show(seen)
                return
            }
            if let sound = choice.audio, !sound.playing { shell.act(.selectAudio(ActionSelectAudio(track: sound.id))) }
            chooseLine(choice.text)
        }

        func sendReport(_ trouble: Trouble, answered: @escaping (Bool) -> Void) {
            guard let play, let body: Data = try? trouble.report(of: play, atMs: seen.positionMs).serializedBytes() else { return }
            Task {
                let (status, _) = await shell.sendStatus("POST", "/v1/reports", body)
                answered((200..<300).contains(status))
            }
        }

        func press(_ word: Word) -> Bool {
            if report.open {
                report.press(word, send: sendReport)
                if !report.open { awake += 1 }
                return true
            }
            if panel.open {
                panel.press(word, shell, seen, sideTracks, chooseLine)
                return true
            }
            // On Apple TV an unused Back leaves the app, so the page acts itself.
            if word == .back {
                switch playerBack(blocked: failed || asking, paused: paused, shown: shown, onBar: zone == .bar) {
                case .hideControls:
                    shown = false
                    zone = .bar
                case .leave: leave()
                }
                return true
            }
            if asking {
                switch word {
                case .left: stay = 0
                case .right: stay = 1
                case .ok:
                    if stay == 0 {
                        if next != nil { goNext() } else { shell.act(.unpause(ActionUnpause())) }
                    } else {
                        leave()
                    }
                default: break
                }
                return true
            }
            let wasHidden = !shown
            awake += 1
            if failed {
                failedAt = failedMove(failedAt, left: word == .left, right: word == .right)
                if word == .ok {
                    if failedAt == .leave {
                        leave()
                    } else if let play, play.hasTitle {
                        shell.act(.play(ActionPlay(episode: play.hasEpisode ? play.episode : nil, title: play.title)))
                    }
                }
                return true
            }
            if word == .ok && zone == .bar && wasHidden {
                if let part { shell.act(.seek(ActionSeek(toMs: Int(part.hasSeekToMs ? part.seekToMs : part.endMs)))) } else if closing != nil { goNext() } else { toggle() }
                return true
            }
            switch zone {
            case .bar:
                switch word {
                case .ok: toggle()
                case .left: seek(-seekStep)
                case .right: seek(seekStep)
                case .up: if !wasHidden { zone = paused ? .rate : .top }
                case .down:
                    if !wasHidden && !choices.isEmpty {
                        zone = .tracks
                        track = max(0, choices.firstIndex { $0.ticked } ?? 0)
                    }
                default: break
                }
            case .tracks:
                switch word {
                case .left: if track > 0 { track -= 1 }
                case .right: if track < choices.count - 1 { track += 1 }
                case .up: zone = .bar
                case .ok: if let choice = choices[safe: track] { choose(choice) }
                default: break
                }
            case .rate:
                switch word {
                case .left: if rate > 0 { rate -= 1 }
                case .right: if rate < rateChoices.count - 1 { rate += 1 }
                case .up: zone = .top
                case .down: zone = .bar
                case .ok:
                    if let title = play?.title {
                        let asked = rateChoices[rate].rating
                        rated = rated == asked ? nil : asked
                        shell.act(.command(ActionCommand(command: .rate(CommandRate(rating: rated, title: title)))))
                    }
                default: break
                }
            case .top:
                switch word {
                case .left: if top > 0 { top -= 1 }
                case .right: if top < controls.count - 1 { top += 1 }
                case .down: zone = paused ? .rate : .bar
                case .ok:
                    if let selected = controls[safe: top] {
                        switch selected {
                        case .back: leave()
                        case .restart: shell.act(.seek(ActionSeek(toMs: 0)))
                        case .next: goNext()
                        case .episodes: browse()
                        case .report: report.show()
                        }
                    }
                default: break
                }
            }
            return true
        }

        // What the remote is on. The controls rise over the picture and fall away again after three
        // seconds, and the picture itself takes no focus, so with the controls down the bar is
        // where Ok lands: that is what is said. This screen has no system control on it at all, so
        // without this a person using a screen reader hears nothing from the moment play starts.
        func hereIs() -> String {
            if asking { return seen.say(stay == 0 ? "player.still.yes" : "player.still.no") }
            if failed {
                return sayBoth(
                    seen.notice ?? seen.say("error.no_source"),
                    seen.say(failedAt == .tryAgain ? "problem.retry" : "player.back")
                )
            }
            if report.open { return report.saying(seen) }
            if panel.open { return panel.saying(seen, sideTracks) }
            switch zone {
            case .top: return controls[safe: top].map { controlWord($0, seen) } ?? ""
            case .rate: return seen.say(rateChoices[safe: rate]?.word ?? "")
            case .tracks: return choices[safe: track]?.word ?? ""
            case .bar: return sayBoth(
                seen.say(paused ? "common.play" : "say.pause"),
                seen.lengthMs > 0
                    ? seen.say("say.position")
                        .fill("at", clock(aim ?? seen.positionMs))
                        .fill("length", clock(seen.lengthMs))
                    : nil
            )
            }
        }

        return ZStack(alignment: .topLeading) {
            Color.black
            // The film. Decoration: it is the thing being watched, not a thing to be read, and it
            // carries no words of its own at any moment. The subtitles are drawn by the player
            // itself and reach no accessibility tree on this surface - see the report's open items.
            Picture(shell: shell).decoration()
            switch play?.state {
            case nil, .resolving?, .starting?, .stalled?, .switching?:
                ProgressView().progressViewStyle(.circular).tint(.white).scaleEffect(2)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            default:
                EmptyView()
            }
            if failed {
                VStack(spacing: 40.ref) {
                    Text(seen.notice ?? seen.say("error.no_source"))
                        .brand(40, 700).foregroundStyle(.white).multilineTextAlignment(.center)
                        .frame(width: 1100.ref)
                    HStack(spacing: 24.ref) {
                        Pill(seen.say("problem.retry"), on: failedAt == .tryAgain)
                        Pill(seen.say("player.back"), on: failedAt == .leave)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if shown && !panel.open && !report.open && !browsing {
                shade
                TopIcons(controls: controls, focus: zone == .top ? top : -1, seen: seen)
                // What is playing: the title's name, and which episode under it. Read as one thing,
                // because the two lines are one answer to one question and the second is a
                // shorthand - "S2: E4" - that means nothing read on its own.
                VStack(alignment: .trailing, spacing: 0) {
                    Text(detail?.name ?? "").brand(34, 700).foregroundStyle(.white)
                    if let episode = play.flatMap({ $0.hasEpisode ? $0.episode : nil }) {
                        Text("S\(number(episode.season)): E\(number(episode.episode))").brand(30).foregroundStyle(.white.opacity(0.75))
                    }
                }
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isHeader)
                .padding(.top, 96.ref)
                .padding(.trailing, 124.ref)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                if paused {
                    // The show's logo above the rating pills while paused, as Android TV draws it
                    // (Watch.kt: a 440 x 120 box at 122, 446, the logo on its bottom left).
                    if let logoUrl = detail?.images.first(where: { $0.role == .logo })?.url {
                        Logo(pictures: shell.pictures, url: logoUrl, width: 440, height: 120, says: detail?.name ?? "")
                            .frame(width: 440.ref, height: 120.ref, alignment: .bottomLeading)
                            .offset(x: 122.ref, y: 446.ref)
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    }
                    RatePills(focus: zone == .rate ? rate : -1, chosen: rated, seen: seen)
                }
                Bar(seen: seen, at: aim ?? seen.positionMs, playing: !paused, on: zone == .bar, live: live)
                TrackStrip(
                    choices: choices, focus: zone == .tracks ? track : -1,
                    chosenWord: seen.say("say.chosen")
                )
            }
            if !failed && !report.open {
                if let age { AgeCard(label: age, words: seen.words) }
                let moment: String? = part?.kind == .intro ? seen.say("player.skip_intro")
                    : part != nil ? seen.say("player.skip_recap")
                    : closing != nil ? seen.say("player.next") : nil
                if let moment { MomentPill(word: moment, on: !shown, raised: shown) }
            }
            SideLine(
                shell: shell,
                fileId: activeSidecarFileId(for: play),
                languageCode: activeSidecarLanguage(for: play)?.lang,
                positionMs: seen.positionMs,
                raised: shown,
                style: SubtitleStyleConfig(from: kept?.subtitleStyle)
            )
            if panel.open { TrackPanel(state: panel, seen: seen, files: sideTracks) }
            // The report is words to read, so it follows the language though the film's controls do not.
            if report.open { ReportPanel(state: report, seen: seen).environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight) }
            if asking { StillAsking(seen: seen, focus: stay) }
            if browsing, let series = detail, let play {
                let here = Address.watch + play.title.rawValue.replacingOccurrences(of: ":", with: "/")
                    + "/\(play.episode.season)/\(play.episode.episode)"
                Episodes(
                    shell: shell, seen: seen, data: series, on: play.episode,
                    // Choosing the one that is playing goes back to it rather than starting it again.
                    open: { address in if address == here { stopBrowsing() } else { shell.swap(address) } },
                    leave: stopBrowsing
                )
                // The page over the player reads as it does on the title page; only the film's controls stay left to right.
                .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .remote(on: !browsing, says: hereIs()) { press($0) }
        // Closing the panel counts as a press: the controls it was opened from come back.
        .task(id: "\(awake) \(paused) \(panel.open) \(report.open) \(browsing)") {
            shown = true
            guard !paused && !panel.open && !report.open && !browsing else { return }
            try? await Task.sleep(nanoseconds: UInt64(shownFor * 1e9))
            if Task.isCancelled { return }
            shown = false
            zone = .bar
        }
        .onChange(of: failed) { failedAt = .tryAgain }
        .onChange(of: "\(play?.title.rawValue ?? "") \(play?.episode.season ?? 0)x\(play?.episode.episode ?? 0)") { browsing = false }
        .onChange(of: shown, initial: true) { _, now in shell.player.lift(now ? wordsHigh : wordsLow) }
        .task(id: play?.title) {
            guard let key = play?.title else { return }
            if let have = seen.detail, have.title == key { detail = have } else {
                detail = await shell.read("/v1/titles/" + key.rawValue.replacingOccurrences(of: ":", with: "/"))
                    .flatMap { try? TitleDetail(serializedBytes: $0) }
            }
            rated = detail.flatMap { $0.hasRating ? $0.rating : nil }
        }
        .task {
            kept = await shell.read("/v1/profiles/me/settings")
                .flatMap { try? ProfileSettings(serializedBytes: $0) }
        }
        .onChange(of: kept) { _, now in
            let look = now?.subtitleStyle ?? [:]
            shell.player.wordsLook(size: Int(look["size"] ?? "") ?? 1, color: look["color"] ?? "#ffffff", background: look["background"] ?? "none")
        }
        // When the next episode is starting, the state moves on and this never reaches the back.
        .task(id: "\(play?.state.word ?? "") \(asking)") {
            guard play?.state == .ended && !asking else { return }
            try? await Task.sleep(nanoseconds: UInt64(endedWait * 1e9))
            if !Task.isCancelled { shell.back() }
        }
        .task(id: aim) {
            guard let target = aim else { return }
            try? await Task.sleep(nanoseconds: UInt64(seekSettle * 1e9))
            if Task.isCancelled { return }
            shell.act(.seek(ActionSeek(toMs: Int(target))))
            try? await Task.sleep(nanoseconds: UInt64(seekCatchUp * 1e9))
            if !Task.isCancelled { aim = nil }
        }
    }
}
