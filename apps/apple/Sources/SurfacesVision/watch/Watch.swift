import Contract
import Ports
import SurfacesShared
import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// How long the controls stay after a press. Twice the television's three seconds: reading along a
/// panel with the eyes is not a press, and nothing here is told that it happens.
private let shownFor = 6.0
private let seekSettle = 0.35
private let seekCatchUp = 1.5
private let endedWait = 0.8

/// The picture the player drew into, kept so the app can show the same film in the system's player.
@MainActor
final class Drawn {
    var picture: Any?
}

/// The system's own full player over a film that is already playing. Only that player can stand in
/// the viewer's surroundings, the cinema among them, and it carries the system's button for them:
/// they are offered there and never started. The app hands this in (`VisionApp/Main.swift`),
/// because a surface may not reach the device's player itself.
public typealias FullPlayer = (_ picture: Any) -> AnyView

#if canImport(UIKit)
private struct Picture: UIViewRepresentable {
    let player: Player
    let drawn: Drawn

    func makeUIView(context: Context) -> UIView {
        let view = player.picture(context) as? UIView ?? UIView()
        drawn.picture = view
        return view
    }

    func updateUIView(_ view: UIView, context: Context) {}
}
#else
private struct Picture: SwiftUI.View {
    let player: Player
    let drawn: Drawn
    var body: some SwiftUI.View { Color.black }
}
#endif

/// True while a film is actively playing and no panel or prompt is asking for the viewer's room back.
func shouldDimSurroundings(_ play: PlayView?, panel: Bool) -> Bool {
    guard !panel, let play else { return false }
    return play.state == .playing && !play.stillAsking
}

/// The film filling the window, with a single slim glass ornament bar below it, Close at top-left,
/// and Volume at top-right. Controls auto-hide during playback.
struct Watch: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    var full: FullPlayer?
    @State private var drawn = Drawn()
    @State private var awake = 1
    @State private var shown = true
    @State private var panel = false
    @State private var cinema = false
    @State private var detail: TitleDetail?
    @State private var rated: Rating?
    @State private var aim: Int64?
    @State private var sound = Loudness()
    @State private var look = SubtitleStyleConfig.standard
    @Environment(\.accessibilityVoiceOverEnabled) private var reader
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some SwiftUI.View {
        let play = seen.play
        let paused = play?.state == .paused
        let showBar = shown && !panel && play?.state != .failed && play?.stillAsking != true
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            ZStack {
                Color.black.ignoresSafeArea()
                Picture(player: shell.player, drawn: drawn)
                    .frame(width: space.size.width, height: space.size.height)
                    .clipped()
                    .decoration()
                // Anywhere on the film brings the controls or puts them away.
                Color.clear.contentShape(Rectangle())
                    .onTapGesture { if shown, !paused { shown = false } else { wake() } }
                    .decoration()
                SidecarSubtitleOverlay(
                    shell: shell, fileId: activeSidecarFileId(for: play), languageCode: activeSidecarLanguage(for: play)?.lang,
                    positionMs: seen.positionMs, bottomPadding: showBar ? 120 : page.of(70), fontSize: page.of(40), style: look
                )
                over(play, paused, page)
            }
            #if os(visionOS)
            .ornament(visibility: showBar ? .visible : .hidden, attachmentAnchor: .scene(.bottom)) {
                bar(play, paused, page)
            }
            #else
            .overlay(alignment: .bottom) {
                if showBar {
                    bar(play, paused, page)
                        .offset(y: 34)
                        .transition(.opacity)
                }
            }
            #endif
            .animation(still ? nil : .easeOut(duration: 0.2), value: showBar)
        }
        .accessibilityAction(.escape) { if panel { panel = false } else { leave() } }
        .accessibilityAction(.magicTap) { flip(paused) }
        .task(id: "\(awake) \(paused) \(panel) \(reader)") {
            shown = true
            guard !paused, !panel, !reader else { return }
            try? await Task.sleep(nanoseconds: UInt64(shownFor * 1e9))
            if !Task.isCancelled { shown = false }
        }
        // One player serves every film and keeps its own level, so it is told the one shown here.
        .onAppear { applyVolume() }
        .onChange(of: shown, initial: true) { _, now in shell.player.lift(now ? 0.16 : 0) }
        .task(id: play?.title) { await read(play?.title) }
        .task {
            guard let body = await shell.read("/v1/profiles/me/settings"), let kept = try? ProfileSettings(serializedBytes: body) else { return }
            look = SubtitleStyleConfig(from: kept.subtitleStyle)
            shell.player.wordsLook(size: look.sizeIndex, color: look.colorHex, background: look.background)
        }
        .task(id: "\(play?.state.word ?? "") \(play?.stillAsking ?? false)") {
            guard play?.state == .ended, play?.stillAsking != true else { return }
            try? await Task.sleep(nanoseconds: UInt64(endedWait * 1e9))
            if !Task.isCancelled { shell.back() }
        }
        .task(id: aim) {
            guard let aim else { return }
            try? await Task.sleep(nanoseconds: UInt64(seekSettle * 1e9))
            guard !Task.isCancelled else { return }
            shell.act(.seek(ActionSeek(toMs: Int(aim))))
            try? await Task.sleep(nanoseconds: UInt64(seekCatchUp * 1e9))
            if !Task.isCancelled { self.aim = nil }
        }
        #if os(visionOS)
        .persistentSystemOverlays(shown ? .automatic : .hidden)
        .preferredSurroundingsEffect(shouldDimSurroundings(play, panel: panel) ? dimmedSurroundings : nil)
        #endif
        #if !os(macOS)
        .fullScreenCover(isPresented: $cinema) {
            if let full, let picture = drawn.picture { full(picture).ignoresSafeArea() }
        }
        #endif
    }

    private func bar(_ play: PlayView?, _ paused: Bool, _ page: Page) -> some SwiftUI.View {
        WatchBar(
            seen: seen, page: page, at: aim ?? seen.positionMs, playing: !paused,
            restart: { aim = seekAim(from: 0, by: 0, length: seen.lengthMs); wake() },
            next: play?.hasNextEpisode == true && !isLive(seen) ? goNext : nil,
            flip: { flip(paused); wake() },
            by: { aim = seekAim(from: aim ?? seen.positionMs, by: $0, length: seen.lengthMs); wake() },
            to: { aim = seekAim(from: $0, by: 0, length: seen.lengthMs); wake() },
            tracks: { panel = true; wake() },
            choose: choose,
            full: full == nil ? nil : { cinema = true }
        )
    }

    @ViewBuilder
    private func over(_ play: PlayView?, _ paused: Bool, _ page: Page) -> some SwiftUI.View {
        if play?.state == .failed {
            Asked(
                words: seen.notice ?? seen.say("error.no_source"), page: page,
                yes: seen.say("problem.retry"), no: seen.say("player.back"), act: again, leave: leave
            )
        } else if play?.stillAsking == true {
            Asked(
                words: seen.say("player.still"), page: page,
                yes: seen.say("player.still.yes"), no: seen.say("player.still.no"),
                act: { if play?.hasNextEpisode == true { goNext() } else { shell.act(.unpause(ActionUnpause())) } }, leave: leave
            )
        } else if panel {
            TrackPanel(shell: shell, seen: seen, page: page) { panel = false; wake() }
        } else {
            switch play?.state {
            case nil, .resolving?, .starting?, .stalled?, .switching?:
                ProgressView().controlSize(.large).tint(Ink)
            default: EmptyView()
            }
            if shown {
                WatchShade()
                .ignoresSafeArea()
                .decoration()
            }
            if let age = seen.windowNow([.ageCard])?.text {
                AgeCard(label: age, page: page, belowTop: shown)
            }
            VStack(alignment: .leading, spacing: 0) {
                if shown {
                    WatchTop(
                        words: seen.words, page: page, level: sound.level, leave: leave,
                        toggleMute: {
                            sound.flip()
                            applyVolume()
                            wake()
                        },
                        setVolume: { next, settled in
                            sound.slide(to: next)
                            if settled { sound.rest() }
                            applyVolume()
                            wake()
                        }
                    )
                    .transition(.opacity)
                }
                Spacer(minLength: 0)
                HStack(alignment: .bottom, spacing: 16) {
                    if shown {
                        VStack(alignment: .leading, spacing: 10) {
                            if paused { rating(page) }
                            titleStamp(play)
                        }
                    }
                    Spacer(minLength: 0)
                    moment(page)
                }
                .padding(.horizontal, 28)
                .padding(.bottom, 54)
            }
            .animation(still ? nil : .easeOut(duration: 0.2), value: shown)
        }
    }

    @ViewBuilder
    private func titleStamp(_ play: PlayView?) -> some SwiftUI.View {
        let name = detail?.name ?? ""
        if !name.isEmpty {
            VStack(alignment: .leading, spacing: 2) {
                Text(name).brand(22, 700).foregroundStyle(Ink).lineLimit(1)
                if let play, play.hasEpisode {
                    Text("S\(number(play.episode.season)): E\(number(play.episode.episode))").brand(16).foregroundStyle(InkSoft)
                }
            }
            .shadow(color: .black.opacity(0.75), radius: 6)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)
        }
    }

    private func rating(_ page: Page) -> some SwiftUI.View {
        HStack(spacing: 12) {
            Reactions(words: seen.words, chosen: rated) { picked in
                guard let title = seen.play?.title else { return }
                rated = rated == picked ? nil : picked
                shell.act(.command(ActionCommand(command: .rate(CommandRate(rating: rated, title: title)))))
            }
            Text(seen.say("player.hint")).brand(16).foregroundStyle(Ink).lineLimit(3)
                .frame(maxWidth: 320 * max(BrandFont.asked, 1), alignment: .leading)
        }
        .padding(10)
        .padding(.trailing, 10)
        .glass(Round.panel)
        .forward(Depth.controls)
    }

    @ViewBuilder
    private func moment(_ page: Page) -> some SwiftUI.View {
        if !isLive(seen) {
            if let part = seen.windowNow([.intro, .recap]) {
                Pill(word: seen.say(part.kind == .intro ? "player.skip_intro" : "player.skip_recap"), first: true, compact: true, page: page) {
                    shell.act(.seek(ActionSeek(toMs: Int(part.hasSeekToMs ? part.seekToMs : part.endMs))))
                }
                .forward(Depth.controls)
            } else if seen.play?.hasNextEpisode == true, seen.windowNow([.credits]) != nil {
                Pill(word: seen.say("player.next"), icon: "icon_next", first: true, compact: true, page: page, act: goNext)
                    .forward(Depth.controls)
            }
        }
    }

    private func applyVolume() {
        shell.player.command(DriverCommand.with { $0.volume = DriverCommand.Volume.with { $0.percent = UInt32(sound.level) } })
    }

    #if os(visionOS)
    private var dimmedSurroundings: SurroundingsEffect {
        if #available(visionOS 2.0, *) { return .dark }
        return .systemDark
    }
    #endif

    private func wake() { awake += 1 }

    private func flip(_ paused: Bool) { shell.act(paused ? .unpause(ActionUnpause()) : .pause(ActionPause())) }

    private func leave() {
        shell.act(.stop(ActionStop()))
        shell.back()
    }

    private func again() {
        guard let play = seen.play, play.hasTitle else { return shell.retry() }
        shell.act(.play(ActionPlay(episode: play.hasEpisode ? play.episode : nil, title: play.title)))
    }

    private func goNext() {
        guard let play = seen.play, play.hasNextEpisode else { return }
        shell.swap("\(watchAddress(play.title))/\(play.nextEpisode.season)/\(play.nextEpisode.episode)")
    }

    private func choose(_ choice: Choice) {
        wake()
        switch choice.leads {
        case .panel: panel = true
        case .nextFile: shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
        case .here:
            if let sound = choice.audio, !sound.selected { shell.act(.selectAudio(ActionSelectAudio(track: sound.id))) }
            shell.act(.selectText(ActionSelectText(track: choice.text?.id)))
        }
    }

    private func read(_ title: TitleKey?) async {
        guard let title else { return }
        if let have = seen.detail, have.title == title { detail = have } else {
            detail = await shell.read("/v1/titles/" + title.rawValue.replacingOccurrences(of: ":", with: "/"))
                .flatMap { try? TitleDetail(serializedBytes: $0) }
        }
        rated = detail.flatMap { $0.hasRating ? $0.rating : nil }
    }
}

/// The shade over the film while its controls are shown.
struct WatchShade: SwiftUI.View {
    var body: some SwiftUI.View {
        VStack(spacing: 0) {
            LinearGradient(colors: [.black.opacity(0.45), .clear], startPoint: .top, endPoint: .bottom)
                .frame(height: 110)
            Spacer(minLength: 0)
            // The film's name stands on the film, from 54 to about 106 points above its foot.
            LinearGradient(
                stops: [
                    .init(color: .clear, location: 0), .init(color: .black.opacity(0.66), location: 0.56),
                    .init(color: .black.opacity(0.76), location: 1),
                ],
                startPoint: .top, endPoint: .bottom
            )
            .frame(height: 250)
        }
    }
}

/// The single slim glass ornament bar under the film: transport, timeline, audio & subtitles,
/// extra icons when wide, and More for narrow widths and quick actions.
struct WatchBar: SwiftUI.View {
    let seen: Seen
    let page: Page
    let at: Int64
    let playing: Bool
    let restart: () -> Void
    let next: (() -> Void)?
    let flip: () -> Void
    let by: (Int64) -> Void
    let to: (Int64) -> Void
    let tracks: () -> Void
    let choose: (Choice) -> Void
    let full: (() -> Void)?

    static let wideLimit: CGFloat = 1140

    var body: some SwiftUI.View {
        let live = isLive(seen)
        let length = live ? 0 : seen.lengthMs
        let compact = page.width < 1040
        let rate = currentRatePercent(for: seen.play)
        let said = live ? clock(at) : seen.say("say.position").fill("at", clock(at)).fill("length", clock(length))
        HStack(spacing: 4) {
            if !live {
                RoundButton(icon: "icon_back_10", says: seen.say("player.back_10"), quiet: false, size: 26) {
                    by(-TimelineLine.step)
                }
            }
            Button(action: flip) {
                Icon(playing ? "icon_pause" : "icon_play", 26, tint: Back)
                    .frame(width: Reach.target, height: Reach.target)
                    .background(Ink, in: Circle())
            }
            .buttonStyle(.plain)
            .reachable(says: seen.say(playing ? "say.pause" : "common.play"), state: said, corner: Reach.target / 2)
            if !live {
                RoundButton(icon: "icon_forward_10", says: seen.say("player.forward_10"), quiet: false, size: 26) {
                    by(TimelineLine.step)
                }
                Text(clock(at)).brand(BrandFont.fixed(15), 600).monospacedDigit().foregroundStyle(Ink)
                    .fixedSize().padding(.leading, 8).padding(.trailing, 6).decoration()
                TimelineLine(atMs: at, lengthMs: length, said: said, by: by, to: to)
                Text(clock(length)).brand(BrandFont.fixed(15), 600).monospacedDigit().foregroundStyle(InkSoft)
                    .fixedSize().padding(.leading, 6).padding(.trailing, 8).decoration()
            } else {
                Text(seen.say("player.live")).brand(BrandFont.fixed(15), 700).foregroundStyle(Ink).padding(.horizontal, 12)
                Spacer(minLength: 0)
            }
            RoundButton(icon: "icon_subtitles", says: seen.say("player.audio_subtitles"), quiet: false, size: 24, act: tracks)
            if !compact {
                if !live { RoundButton(icon: "icon_restart", says: seen.say("player.restart"), quiet: false, size: 22, act: restart) }
                if let next { RoundButton(icon: "icon_next", says: seen.say("player.next"), quiet: false, size: 22, act: next) }
                if !live {
                    RoundButton(
                        icon: "icon_speed", says: seen.say("player.speed"),
                        state: number(playbackRateLabel(rate)), quiet: false, size: 22, act: tracks
                    )
                }
                if let full { RoundButton(icon: "icon_full_screen", says: seen.say("player.full_screen"), quiet: false, size: 22, act: full) }
            }
            moreMenu(live: live, rate: rate)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .frame(maxWidth: min(page.width - 48, Self.wideLimit))
        .glassCapsule()
        .forward(Depth.controls)
    }

    private func moreMenu(live: Bool, rate: UInt32) -> some SwiftUI.View {
        Menu {
            if !live {
                Button(seen.say("player.restart"), action: restart)
            }
            if let next {
                Button(seen.say("player.next"), action: next)
            }
            Button(seen.say("player.audio_subtitles"), action: tracks)
            ForEach(Array(choicesOf(seen).enumerated()), id: \.offset) { _, choice in
                if choice.leads != .panel {
                    Button { choose(choice) } label: {
                        if choice.ticked { Label(choice.word, systemImage: "checkmark") } else { Text(choice.word) }
                    }
                }
            }
            if !live {
                Button("\(seen.say("player.speed")) \(number(playbackRateLabel(rate)))", action: tracks)
            }
            if let full {
                Button(seen.say("player.full_screen"), action: full)
            }
        } label: {
            Icon("icon_more", 24, tint: Ink)
                .frame(width: Reach.target, height: Reach.target)
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .reachable(says: seen.say("say.more_options"), corner: Reach.target / 2)
    }
}

struct AgeCard: SwiftUI.View {
    let label: String
    let page: Page
    var belowTop = false

    var body: some SwiftUI.View {
        HStack(spacing: 14) {
            Rectangle().fill(Accent).frame(width: 5)
            Text(label).brand(page.of(44), 700).foregroundStyle(Ink).shadow(color: .black, radius: 6)
        }
        .frame(height: page.of(84))
        .padding(.horizontal, page.edge)
        .padding(.top, belowTop ? 96 : page.edge)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .combine)
        .allowsHitTesting(false)
    }
}
