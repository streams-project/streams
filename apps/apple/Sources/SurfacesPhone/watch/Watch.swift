import Contract
import Ports
import SurfacesShared
import SwiftUI
import UIKit

private struct AirPlayPicker: UIViewRepresentable {
    let player: Player

    func makeUIView(context: Context) -> UIView {
        player.airPlayPicker() as? UIView ?? UIView()
    }

    func updateUIView(_ uiView: UIView, context: Context) {}
}

/// The picture of what plays, from the player port.
private struct Picture: UIViewRepresentable {
    let shell: Shell

    func makeUIView(context: Context) -> UIView {
        shell.player.picture(context) as? UIView ?? UIView()
    }

    func updateUIView(_ view: UIView, context: Context) {}
}

private let controlsFor = 3.0
private let endedWait = 0.8

private let watchShade = LinearGradient(
    stops: [
        .init(color: .black.opacity(0.7), location: 0),
        .init(color: .black.opacity(0.35), location: 0.3),
        .init(color: .black.opacity(0.35), location: 0.6),
        .init(color: .black.opacity(0.8), location: 1),
    ],
    startPoint: .top,
    endPoint: .bottom
)

/// The film with what works it: the ways to leave and to send it elsewhere at the top, three large
/// controls in the middle, and at the foot its line and a row of things to open. All of it goes away
/// by itself, and a tap brings it back. No reference was captured for it: a playing film is
/// protected from being photographed.
public struct Watch: View {
    /// What stands over the film, when something does.
    private enum Over { case tracks, speed, episodes, report }

    let shell: Shell
    let seen: Seen
    @State private var woke = 1
    @State private var shown = true
    @State private var locked = false
    @State private var over: Over?
    @State private var dragging = false
    @State private var scrubMs: Double = 0
    @State private var detail: TitleDetail?
    @State private var resumeAfterEpisodes = false
    @State private var kept: ProfileSettings?
    /// Which side was tapped twice, and how many times in a row.
    @State private var leapt: (forward: Bool, count: Int)?

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        let play = seen.play
        let playing = play?.state == .playing
        let failed = play?.state == .failed
        let asking = play?.stillAsking == true
        let displayMs = dragging ? Int64(scrubMs.rounded()) : seen.positionMs
        let position = positionWords(seen, at: displayMs)
        let offer = seen.lengthMs > 0 ? activeSkipOffer(play: play, positionMs: seen.positionMs) : nil

        GeometryReader { room in
            let wide = room.size.width >= 560
            ZStack {
                Color.black.ignoresSafeArea()
                Picture(shell: shell).ignoresSafeArea().decoration()

                SidecarSubtitleOverlay(
                    shell: shell,
                    fileId: activeSidecarFileId(for: play),
                    languageCode: activeSidecarLanguage(for: play)?.lang,
                    positionMs: seen.positionMs,
                    bottomPadding: shown && !locked ? (wide ? 122 : 150) : 28,
                    fontSize: 18,
                    style: SubtitleStyleConfig(from: kept?.subtitleStyle)
                )

                if !failed && !asking { ground(room.size, playing, position) }
                if let leapt { Leap(forward: leapt.forward).id(leapt.count).allowsHitTesting(false) }

                switch play?.state {
                case nil, .resolving?, .starting?, .stalled?, .switching?:
                    // The large controls make room for it: only one thing stands in the middle.
                    ProgressView()
                        .progressViewStyle(.circular)
                        .tint(.white)
                        .scaleEffect(1.8)
                        .accessibilityLabel(seen.say("say.loading"))
                        .unread(seen.say("say.loading").isEmpty)
                default:
                    EmptyView()
                }

                if failed { refused } else if asking { still } else if locked { lock } else {
                    controls(wide, displayMs, position, offer)
                        .opacity(over == nil ? 1 : 0)
                        .unread(over != nil)
                }

                if !locked, !failed, !asking, let over { panel(over).transition(.opacity) }
            }
            .frame(width: room.size.width, height: room.size.height)
        }
        .background(Color.black.ignoresSafeArea())
        .environment(\.layoutDirection, .leftToRight)
        .animation(.easeOut(duration: 0.2), value: shown)
        .animation(.easeOut(duration: 0.2), value: over)
        .wholeGlass(bare: !shown)
        .task(id: "\(woke) \(playing) \(dragging) \(over == nil) \(locked) \(shown)") {
            // A reader finds what is on the screen by going through it, which takes longer than this.
            guard shown, playing, !dragging, over == nil, !UIAccessibility.isVoiceOverRunning else { return }
            try? await Task.sleep(for: .seconds(controlsFor))
            if !Task.isCancelled { shown = false }
        }
        .task(id: play?.title) {
            detail = nil
            guard let key = play?.title else { return }
            let found: TitleDetail?
            if let have = seen.detail, have.title == key {
                found = have
            } else {
                found = await shell.read("/v1/titles/" + key.rawValue.replacingOccurrences(of: ":", with: "/"), as: TitleDetail.self)
            }
            guard !Task.isCancelled, found?.title == key else { return }
            detail = found
        }
        .task { kept = await shell.read("/v1/profiles/me/settings", as: ProfileSettings.self) }
        .onChange(of: kept) { _, now in
            let look = SubtitleStyleConfig(from: now?.subtitleStyle)
            shell.player.wordsLook(size: look.sizeIndex, color: look.colorHex, background: look.background)
        }
        .onChange(of: play?.title) { _, _ in resetPanel() }
        .onChange(of: play?.hasEpisode == true ? play?.episode : nil) { _, _ in resetPanel() }
        .task(id: "\(play?.state.word ?? "") \(asking)") {
            guard play?.state == .ended && !asking else { return }
            try? await Task.sleep(for: .seconds(endedWait))
            if !Task.isCancelled { shell.back() }
        }
    }

    // MARK: - What a tap does

    private var playing: Bool { seen.play?.state == .playing }

    private func toggle() {
        woke += 1
        shell.act(playing ? .pause(ActionPause()) : .unpause(ActionUnpause()))
    }

    private func leave() {
        shell.act(.stop(ActionStop()))
        shell.back()
    }

    private func seek(forward: Bool) {
        woke += 1
        shell.act(.seek(ActionSeek(toMs: forward ? seekForwardTarget(seen.positionMs, lengthMs: seen.lengthMs) : seekBackTarget(seen.positionMs))))
    }

    private func open(_ what: Over) {
        woke += 1
        if what == .episodes {
            resumeAfterEpisodes = playing
            if playing { shell.act(.pause(ActionPause())) }
        }
        over = what
    }

    private func resetPanel() {
        over = nil
        resumeAfterEpisodes = false
        woke += 1
    }

    /// The film itself: one tap shows or hides the controls, two at a side go ten seconds that way.
    private func ground(_ size: CGSize, _ playing: Bool, _ position: String) -> some View {
        let label = locked ? seen.say("player.unlock") : seen.say(playing ? "say.pause" : "common.play")
        return Color.clear
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
            #if os(tvOS)
            .onTapGesture { shown.toggle() }
            #else
            .gesture(
                SpatialTapGesture(count: 2)
                    .onEnded { tap in
                        guard !locked else { return }
                        let forward = tap.location.x > size.width / 2
                        leapt = (forward, (leapt?.count ?? 0) + 1)
                        seek(forward: forward)
                    }
                    .exclusively(before: TapGesture().onEnded {
                        shown.toggle()
                        if shown { woke += 1 }
                    })
            )
            #endif
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label)
            .accessibilityValue(locked ? "" : position)
            .accessibilityAddTraits(.isButton)
            .accessibilityAction {
                if locked { shown = true; woke += 1 } else { toggle() }
            }
            .unread(shown || over != nil || label.isEmpty)
    }

    // MARK: - The controls

    private func controls(_ wide: Bool, _ displayMs: Int64, _ position: String, _ offer: PhoneSkipOffer?) -> some View {
        ZStack {
            if shown { watchShade.ignoresSafeArea().allowsHitTesting(false).transition(.opacity) }
            if shown, !dragging, !waiting { middle(wide).transition(.opacity) }
            VStack(spacing: 0) {
                if shown, !dragging { top.transition(.opacity) }
                Spacer(minLength: 0)
                if let offer, !dragging, !seen.say(offer.labelKey).isEmpty {
                    skip(offer).padding(.bottom, shown ? 6 : 24)
                }
                if shown {
                    VStack(spacing: 2) {
                        HStack(spacing: 14) {
                            Timeline(shell: shell, seen: seen, woke: $woke, dragging: $dragging, scrubMs: $scrubMs, position: position)
                            // What is left, and not how long it is: that is what is wanted here.
                            Text(seen.lengthMs > 0 ? phoneClock(seen.lengthMs - displayMs) : phoneClock(displayMs))
                                .brand(14, 500)
                                .foregroundStyle(.white)
                                .monospacedDigit()
                                .frame(minWidth: 46, alignment: .trailing)
                                .decoration()
                        }
                        foot(wide).opacity(dragging ? 0 : 1)
                    }
                    .transition(.opacity)
                }
            }
            .padding(.horizontal, wide ? 24 : 14)
            .padding(.bottom, wide ? 6 : 14)
        }
    }

    /// Something is on its way, and the wheel stands where the large controls would.
    private var waiting: Bool {
        switch seen.play?.state {
        case nil, .resolving?, .starting?, .switching?: true
        default: false
        }
    }

    private var top: some View {
        ZStack {
            let name = detail?.name ?? ""
            let part = seen.play.flatMap { $0.hasEpisode ? $0.episode : nil }.map {
                [seen.say("title.season.number").fill("n", number($0.season)), seen.say("title.episode").fill("n", number($0.episode))]
                    .filter { !$0.isEmpty }.joined(separator: " · ")
            } ?? ""
            // Nothing stands here until there is a name to read.
            if !name.isEmpty || !part.isEmpty {
                VStack(spacing: 2) {
                    if !name.isEmpty { Text(name).brand(17, 700).foregroundStyle(.white).lineLimit(1) }
                    if !part.isEmpty { Text(part).brand(13, 400).foregroundStyle(quietInk).lineLimit(1) }
                }
                .padding(.horizontal, 110)
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isHeader)
            }
            HStack(spacing: 4) {
                Button(action: leave) { Icon("icon_back", 26).frame(width: 48, height: 48) }
                    .buttonStyle(Pressed())
                    .says(seen.say("player.back"))
                Spacer()
                if Trouble.offered(seen) {
                    Button { open(.report) } label: { Icon("icon_report", 22).frame(width: 48, height: 48) }
                        .buttonStyle(Pressed())
                        .says(seen.say(Trouble.heading))
                }
                if shell.player.isPictureInPictureSupported, !seen.say("player.pip").isEmpty {
                    Button {
                        woke += 1
                        shell.player.togglePictureInPicture()
                    } label: {
                        Image(systemName: shell.player.isPictureInPictureActive ? "pip.exit" : "pip.enter")
                            .font(.system(size: 19, weight: .medium))
                            .foregroundStyle(.white)
                            .frame(width: 48, height: 48)
                    }
                    .buttonStyle(Pressed())
                    .says(seen.say("player.pip"))
                }
                if !seen.say("say.cast").isEmpty {
                    AirPlayPicker(player: shell.player).frame(width: 40, height: 40).accessibilityLabel(seen.say("say.cast"))
                }
            }
        }
        .frame(minHeight: 56)
    }

    private func middle(_ wide: Bool) -> some View {
        HStack(spacing: wide ? 96 : 44) {
            large("icon_back_10", 40, "player.back_10") { seek(forward: false) }
            large(playing ? "icon_pause" : "icon_play", 52, playing ? "say.pause" : "common.play", go: toggle)
            large("icon_forward_10", 40, "player.forward_10") { seek(forward: true) }
        }
    }

    private func large(_ icon: String, _ size: CGFloat, _ says: String, go: @escaping () -> Void) -> some View {
        Button(action: go) { Icon(icon, size).frame(width: 76, height: 76) }
            .buttonStyle(Pressed())
            .says(seen.say(says))
    }

    private func skip(_ offer: PhoneSkipOffer) -> some View {
        HStack {
            Spacer()
            LightButton(word: seen.say(offer.labelKey)) {
                woke += 1
                switch offer.target {
                case .seek(let to): shell.act(.seek(ActionSeek(toMs: to)))
                case .next(let address): shell.swap(address)
                }
            }
        }
    }

    /// The things to open, spread evenly: a picture and a word each, side by side where there is
    /// room for them all and one over the other where there is not.
    private func foot(_ wide: Bool) -> some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 0) { things(beside: true) }
            HStack(alignment: .top, spacing: 0) { things(beside: false) }
        }
        .frame(minHeight: 50)
    }

    @ViewBuilder
    private func things(beside: Bool) -> some View {
        let play = seen.play
        let rate = number(playbackRateLabel(currentRatePercent(for: play)))
        thing("icon_speed", seen.say("player.speed"), beside, says: nil, state: rate) { open(.speed) }
        thing("icon_lock_open", seen.say("player.lock"), beside, says: nil) {
            locked = true
            shown = true
            woke += 1
        }
        if let play, play.hasEpisode, detail?.seasons.isEmpty == false {
            thing("icon_episodes", seen.say("title.episodes_more"), beside, says: nil) { open(.episodes) }
        }
        thing("icon_subtitles", seen.say("player.audio_subtitles"), beside, says: sayBoth(seen.say("player.audio"), seen.say("player.subtitles"))) { open(.tracks) }
        // Beside the offer of it at the end there would be two of the same.
        if let play, play.hasNextEpisode, activeSkipOffer(play: play, positionMs: seen.positionMs)?.labelKey != "player.next" {
            thing("icon_next", seen.say("player.next"), beside, says: nil) {
                shell.swap(watchAddress(play.title, play.nextEpisode.season, play.nextEpisode.episode))
            }
        }
    }

    private func thing(_ icon: String, _ word: String, _ beside: Bool, says: String?, state: String = "", go: @escaping () -> Void) -> some View {
        Button(action: go) {
            Group {
                if beside {
                    HStack(spacing: 8) {
                        Icon(icon, 22)
                        Text(word).brand(14, 600).foregroundStyle(.white).lineLimit(1).fixedSize()
                        if !state.isEmpty { Text("(\(state))").brand(14, 600).foregroundStyle(.white).fixedSize() }
                    }
                    .padding(.horizontal, 8)
                } else {
                    VStack(spacing: 4) {
                        Icon(icon, 22)
                        Text(state.isEmpty ? word : state).brand(11, 600).foregroundStyle(.white).lineLimit(2).minimumScaleFactor(0.8).multilineTextAlignment(.center)
                    }
                }
            }
            .frame(maxWidth: .infinity, minHeight: 50)
        }
        .buttonStyle(Pressed())
        .says(says ?? word, state: state)
    }

    // MARK: - Over the film

    @ViewBuilder
    private func panel(_ what: Over) -> some View {
        let close = { resetPanel() }
        switch what {
        case .tracks: WatchTrackSheet(shell: shell, seen: seen, onDismiss: close)
        case .speed: SpeedPanel(shell: shell, seen: seen, close: close)
        case .report: ReportPanel(shell: shell, seen: seen, close: close)
        case .episodes:
            if let detail, let play = seen.play, play.hasEpisode {
                EpisodesPanel(shell: shell, seen: seen, detail: detail, playing: play.episode) { resume in
                    if resume && resumeAfterEpisodes { shell.act(.unpause(ActionUnpause())) }
                    resetPanel()
                }
            }
        }
    }

    /// Nothing answers a touch but this, so a hand or a pocket cannot stop the film.
    @ViewBuilder
    private var lock: some View {
        if shown {
            Button {
                locked = false
                woke += 1
            } label: {
                VStack(spacing: 10) {
                    Icon("icon_locked", 24, tint: Back).frame(width: 56, height: 56).background(.white, in: Circle())
                    Text(seen.say("player.unlock")).brand(15, 700).foregroundStyle(.white).shadow(color: .black, radius: 3)
                }
                .padding(12)
            }
            .buttonStyle(Pressed())
            .saysItsWords()
            .frame(maxHeight: .infinity, alignment: .bottom)
            .padding(.bottom, 20)
            .transition(.opacity)
        }
    }

    private var refused: some View {
        ZStack(alignment: .topLeading) {
            Color.black.opacity(0.75).ignoresSafeArea()
            Problem(title: seen.notice.map { seen.words[$0] ?? $0 } ?? seen.say("error.no_source"), action: seen.say("problem.retry")) {
                if let play = seen.play, play.hasTitle {
                    shell.act(.play(ActionPlay(episode: play.hasEpisode ? play.episode : nil, title: play.title)))
                } else {
                    shell.retry()
                }
            }
            Button(action: leave) { Icon("icon_back", 26).frame(width: 48, height: 48) }
                .buttonStyle(Pressed())
                .says(seen.say("player.back"))
                .padding(.leading, 12)
                .padding(.top, 4)
        }
    }

    private var still: some View {
        ZStack {
            Color.black.opacity(0.85).ignoresSafeArea()
            VStack(spacing: 14) {
                Text(seen.say("player.still"))
                    .brand(24, 700)
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.center)
                    .accessibilityAddTraits(.isHeader)
                    .padding(.bottom, 10)
                LightButton(word: seen.say("player.still.yes")) {
                    if let play = seen.play, play.hasNextEpisode {
                        shell.swap(watchAddress(play.title, play.nextEpisode.season, play.nextEpisode.episode))
                    } else {
                        shell.act(.unpause(ActionUnpause()))
                    }
                }
                QuietButton(word: seen.say("player.still.no"), go: leave)
            }
            .padding(24)
        }
    }
}

/// The mark of ten seconds gone or come, at the side that was tapped, for a moment.
private struct Leap: View {
    let forward: Bool
    @State private var gone = false

    var body: some View {
        Icon(forward ? "icon_forward_10" : "icon_back_10", 46)
            .frame(width: 104, height: 104)
            .background(Color.white.opacity(0.16), in: Circle())
            .scaleEffect(gone ? 1.12 : 0.92)
            .opacity(gone ? 0 : 1)
            .frame(maxWidth: .infinity, alignment: forward ? .trailing : .leading)
            .padding(.horizontal, 64)
            .onAppear { withAnimation(.easeOut(duration: 0.6)) { gone = true } }
            .decoration()
    }
}
