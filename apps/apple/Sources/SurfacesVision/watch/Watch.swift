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

/// The film alone, and the controls on glass in front of it while they are wanted.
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
    @State private var look = SubtitleStyleConfig.standard
    @Environment(\.accessibilityVoiceOverEnabled) private var reader
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some SwiftUI.View {
        let play = seen.play
        let paused = play?.state == .paused
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            ZStack {
                Color.black.ignoresSafeArea()
                Picture(player: shell.player, drawn: drawn).decoration()
                // Anywhere on the film brings the controls or puts them away.
                Color.clear.contentShape(Rectangle())
                    .onTapGesture { if shown, !paused { shown = false } else { wake() } }
                    .decoration()
                SidecarSubtitleOverlay(
                    shell: shell, fileId: activeSidecarFileId(for: play), languageCode: activeSidecarLanguage(for: play)?.lang,
                    positionMs: seen.positionMs, bottomPadding: shown ? 290 : page.of(70), fontSize: page.of(40), style: look
                )
                over(play, paused, page)
            }
        }
        .accessibilityAction(.escape) { if panel { panel = false } else { leave() } }
        .accessibilityAction(.magicTap) { flip(paused) }
        .task(id: "\(awake) \(paused) \(panel) \(reader)") {
            shown = true
            guard !paused, !panel, !reader else { return }
            try? await Task.sleep(nanoseconds: UInt64(shownFor * 1e9))
            if !Task.isCancelled { shown = false }
        }
        .onChange(of: shown, initial: true) { _, now in shell.player.lift(now ? 0.34 : 0) }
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
        #endif
        #if !os(macOS)
        .fullScreenCover(isPresented: $cinema) {
            if let full, let picture = drawn.picture { full(picture).ignoresSafeArea() }
        }
        #endif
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
            if let age = seen.windowNow([.ageCard])?.text { AgeCard(label: age, page: page) }
            VStack(alignment: .leading, spacing: 16) {
                Spacer(minLength: 0)
                HStack(alignment: .bottom) {
                    if shown, paused { rating(page) }
                    Spacer(minLength: 0)
                    moment(page)
                }
                .frame(maxWidth: panelWide)
                .frame(maxWidth: .infinity)
                if shown {
                    WatchPanel(
                        shell: shell, seen: seen, page: page, name: detail?.name ?? "", at: aim ?? seen.positionMs, playing: !paused,
                        leave: leave, next: play?.hasNextEpisode == true && !isLive(seen) ? goNext : nil,
                        flip: { flip(paused); wake() },
                        by: { aim = seekAim(from: aim ?? seen.positionMs, by: $0, length: seen.lengthMs); wake() },
                        to: { aim = seekAim(from: $0, by: 0, length: seen.lengthMs); wake() },
                        choose: choose, full: full == nil ? nil : { cinema = true }
                    )
                    .transition(.opacity)
                }
            }
            .padding(24)
            .animation(still ? nil : .easeOut(duration: 0.2), value: shown)
        }
    }

    private func rating(_ page: Page) -> some SwiftUI.View {
        HStack(spacing: 12) {
            Reactions(words: seen.words, chosen: rated) { picked in
                guard let title = seen.play?.title else { return }
                rated = rated == picked ? nil : picked
                shell.act(.command(ActionCommand(command: .rate(CommandRate(rating: rated, title: title)))))
            }
            Text(seen.say("player.hint")).brand(17).foregroundStyle(Ink).lineLimit(3).frame(maxWidth: 340 * max(BrandFont.asked, 1), alignment: .leading)
        }
        .padding(12)
        .padding(.trailing, 12)
        .glass(Round.panel)
        .forward(Depth.controls)
    }

    @ViewBuilder
    private func moment(_ page: Page) -> some SwiftUI.View {
        if !isLive(seen) {
            if let part = seen.windowNow([.intro, .recap]) {
                Pill(word: seen.say(part.kind == .intro ? "player.skip_intro" : "player.skip_recap"), first: true, page: page) {
                    shell.act(.seek(ActionSeek(toMs: Int(part.hasSeekToMs ? part.seekToMs : part.endMs))))
                }
                .forward(Depth.controls)
            } else if seen.play?.hasNextEpisode == true, seen.windowNow([.credits]) != nil {
                Pill(word: seen.say("player.next"), icon: "icon_next", first: true, page: page, act: goNext).forward(Depth.controls)
            }
        }
    }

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

/// The controls stop growing here; what stands above them keeps to the same two sides.
private let panelWide: CGFloat = 1180

/// The controls: where to go, where the film is, and what is heard and read.
struct WatchPanel: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let page: Page
    let name: String
    let at: Int64
    let playing: Bool
    let leave: () -> Void
    let next: (() -> Void)?
    let flip: () -> Void
    let by: (Int64) -> Void
    let to: (Int64) -> Void
    let choose: (Choice) -> Void
    let full: (() -> Void)?

    var body: some SwiftUI.View {
        let live = isLive(seen)
        VStack(spacing: 12) {
            HStack(spacing: 12) {
                Pill(word: seen.say("player.back"), icon: "icon_back", compact: true, page: page, act: leave).fixedSize(horizontal: true, vertical: false)
                if !live { Pill(word: seen.say("player.restart"), icon: "icon_restart", compact: true, page: page) { to(0) }.fixedSize(horizontal: true, vertical: false) }
                if let next { Pill(word: seen.say("player.next"), icon: "icon_next", compact: true, page: page, act: next).fixedSize(horizontal: true, vertical: false) }
                Spacer(minLength: 0)
                VStack(alignment: .trailing, spacing: 2) {
                    Text(name).brand(20, 700).foregroundStyle(Ink).lineLimit(1)
                    if let play = seen.play, play.hasEpisode {
                        Text("S\(number(play.episode.season)): E\(number(play.episode.episode))").brand(17).foregroundStyle(InkSoft)
                    }
                }
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isHeader)
            }
            PlayRow(words: seen.words, atMs: at, lengthMs: live ? 0 : seen.lengthMs, playing: playing, flip: flip, by: by, to: to)
            HStack(spacing: 12) {
                ScrollView(.horizontal) {
                    HStack(spacing: 12) {
                        ForEach(Array(choicesOf(seen).enumerated()), id: \.offset) { _, choice in
                            Pill(
                                word: choice.word, icon: choice.ticked ? "icon_check" : nil,
                                state: choice.ticked ? seen.say("say.chosen") : "", compact: true, page: page
                            ) { choose(choice) }
                        }
                    }
                }
                .scrollIndicators(.hidden)
                if let full {
                    RoundButton(icon: "icon_full_screen", says: seen.say("player.full_screen"), act: full)
                }
            }
        }
        .padding(20)
        .frame(maxWidth: panelWide)
        .glass(Round.panel)
        .forward(Depth.controls)
        .frame(maxWidth: .infinity)
    }
}

struct AgeCard: SwiftUI.View {
    let label: String
    let page: Page

    var body: some SwiftUI.View {
        HStack(spacing: 14) {
            Rectangle().fill(Accent).frame(width: 5)
            Text(label).brand(page.of(44), 700).foregroundStyle(Ink).shadow(color: .black, radius: 6)
        }
        .frame(height: page.of(84))
        .padding(page.edge)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .combine)
        .allowsHitTesting(false)
    }
}
