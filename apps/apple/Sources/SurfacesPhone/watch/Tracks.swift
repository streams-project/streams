import Contract
import Ports
import SurfacesShared
import SwiftUI

/// One sound or one language of words, with a tick before the one in use.
struct TrackLine: View {
    let title: String
    let chosen: Bool
    let chosenWord: String
    let select: () -> Void

    var body: some View {
        Button(action: select) {
            HStack(spacing: 14) {
                Icon("icon_check", 20).opacity(chosen ? 1 : 0)
                Text(title)
                    .brand(17, chosen ? 700 : 400)
                    .foregroundStyle(chosen ? .white : quietInk)
                    .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .frame(minHeight: 46)
        }
        .buttonStyle(Pressed())
        .saysItsWords(state: chosen ? chosenWord : "", on: chosen)
    }
}

struct TrackHead: View {
    let word: String

    var body: some View {
        Text(word)
            .brand(20, 700)
            .foregroundStyle(.white)
            .accessibilityAddTraits(.isHeader)
            .padding(.leading, 34)
            .padding(.bottom, 8)
    }
}

/// What can be heard.
struct SoundList: View {
    let shell: Shell
    let seen: Seen
    let onPick: () -> Void

    var body: some View {
        let sounds = uniqueTracks(seen.audio)
        if !sounds.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                TrackHead(word: seen.say("player.audio"))
                ForEach(sounds, id: \.id) { sound in
                    TrackLine(title: phoneTrackName(sound, seen.language), chosen: sound.selected == true, chosenWord: seen.say("say.chosen")) {
                        shell.act(.selectAudio(ActionSelectAudio(track: sound.id)))
                        onPick()
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// What can be read, from the film itself and from the files the service found for it.
struct WordList: View {
    let shell: Shell
    let seen: Seen
    let onPick: () -> Void

    var body: some View {
        let lines = uniqueTracks(seen.text)
        let file = activeSidecarFileId(for: seen.play)
        let chosenWord = seen.say("say.chosen")
        VStack(alignment: .leading, spacing: 0) {
            TrackHead(word: seen.say("player.subtitles"))
            TrackLine(title: seen.say("player.subtitles_off"), chosen: file == nil && !lines.contains { $0.selected == true }, chosenWord: chosenWord) {
                pick(nil)
            }
            ForEach(lines, id: \.id) { line in
                TrackLine(title: phoneTrackName(line, seen.language), chosen: file == nil && line.selected == true, chosenWord: chosenWord) { pick(line.id) }
            }
            ForEach(sidecarLanguages(for: seen.play), id: \.lang) { language in
                if let first = language.files.first {
                    TrackLine(
                        title: language.label.isEmpty ? language.lang : language.label,
                        chosen: file != nil && language.files.contains { $0.id == file }, chosenWord: chosenWord
                    ) { pick(first.id) }
                }
            }
            if activeSidecarHasMultipleFiles(for: seen.play) {
                Button { shell.act(.nextSubtitleFile(ActionNextSubtitleFile())) } label: {
                    Text(seen.say("player.next_subtitle")).brand(16, 700).foregroundStyle(.white).underline().padding(.leading, 34).frame(minHeight: 46)
                }
                .buttonStyle(Pressed())
                .saysItsWords()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func pick(_ track: String?) {
        shell.act(.selectText(ActionSelectText(track: track)))
        onPick()
    }
}

/// Both lists, one under the other.
struct WatchTrackLists: View {
    let shell: Shell
    let seen: Seen
    let onPick: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 28) {
            SoundList(shell: shell, seen: seen, onPick: onPick)
            WordList(shell: shell, seen: seen, onPick: onPick)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A page over the film: the film stays behind it, dark, and a cross at the end closes it.
struct OverFilm<Content: View>: View {
    let closeSays: String
    let rtl: Bool
    let close: () -> Void
    @ViewBuilder var content: Content

    var body: some View {
        ZStack(alignment: .topTrailing) {
            Color.black.opacity(0.9).ignoresSafeArea().contentShape(Rectangle()).decoration()
            content.frame(maxWidth: .infinity, maxHeight: .infinity)
            RoundClose(says: closeSays, size: 40, go: close).padding(8)
        }
        .environment(\.layoutDirection, rtl ? .rightToLeft : .leftToRight)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, close)
    }
}

/// Sound and words side by side where the page is wide, each with its own way down.
struct WatchTrackSheet: View {
    let shell: Shell
    let seen: Seen
    let onDismiss: () -> Void

    var body: some View {
        OverFilm(closeSays: seen.say("say.close"), rtl: seen.rtl, close: onDismiss) {
            GeometryReader { room in
                if room.size.width >= 560 {
                    HStack(alignment: .top, spacing: 40) {
                        if !seen.audio.isEmpty { down { SoundList(shell: shell, seen: seen, onPick: {}) } }
                        down { WordList(shell: shell, seen: seen, onPick: {}) }
                    }
                    .padding(.horizontal, 40)
                } else {
                    down { WatchTrackLists(shell: shell, seen: seen, onPick: {}) }.padding(.horizontal, 20)
                }
            }
        }
    }

    private func down(@ViewBuilder _ list: () -> some View) -> some View {
        ScrollView(showsIndicators: false) { list().padding(.top, 28).padding(.bottom, 32) }.scrollBounceBehavior(.basedOnSize)
    }
}

/// How fast it plays: the speeds in a line, a point on the one in use.
struct SpeedPanel: View {
    let shell: Shell
    let seen: Seen
    let close: () -> Void

    var body: some View {
        let now = currentRatePercent(for: seen.play)
        OverFilm(closeSays: seen.say("say.close"), rtl: seen.rtl, close: close) {
            VStack(spacing: 34) {
                Text(seen.say("player.speed")).brand(20, 700).foregroundStyle(.white).accessibilityAddTraits(.isHeader)
                HStack(spacing: 0) {
                    ForEach(playbackRates, id: \.self) { rate in
                        let on = rate == now
                        Button { shell.act(.setRate(ActionSetRate(percent: rate))) } label: {
                            VStack(spacing: 14) {
                                Circle().fill(.white).frame(width: on ? 24 : 10, height: on ? 24 : 10).frame(height: 26)
                                Text(number(playbackRateLabel(rate))).brand(16, on ? 700 : 400).foregroundStyle(on ? .white : quietInk).fixedSize()
                            }
                            .frame(maxWidth: .infinity, minHeight: 72)
                        }
                        .buttonStyle(Pressed())
                        .saysItsWords(on: on)
                    }
                }
                .background(alignment: .top) {
                    GeometryReader { line in
                        Rectangle()
                            .fill(Color.white.opacity(0.4))
                            .frame(width: line.size.width * CGFloat(playbackRates.count - 1) / CGFloat(playbackRates.count), height: 2)
                            .position(x: line.size.width / 2, y: 13 + (line.size.height - 72) / 2 + 3)
                    }
                    .decoration()
                }
                .environment(\.layoutDirection, .leftToRight)
                .frame(maxWidth: 520)
            }
            .padding(.horizontal, 16)
        }
    }
}

/// The other episodes, a season at a time, without leaving the film.
struct EpisodesPanel: View {
    let shell: Shell
    let seen: Seen
    let detail: TitleDetail
    let playing: EpisodeRef
    let close: (Bool) -> Void

    @State private var season: UInt32
    @State private var episodes: [Episode]?
    @State private var refused = false
    /// The server says whether this series' episodes may be kept here.
    @State private var keeps = false

    init(shell: Shell, seen: Seen, detail: TitleDetail, playing: EpisodeRef, close: @escaping (Bool) -> Void) {
        self.shell = shell
        self.seen = seen
        self.detail = detail
        self.playing = playing
        self.close = close
        _season = State(initialValue: playing.season)
    }

    var body: some View {
        OverFilm(closeSays: seen.say("say.close"), rtl: seen.rtl, close: { close(true) }) {
            VStack(alignment: .leading, spacing: 14) {
                Text(detail.name).brand(20, 700).foregroundStyle(.white).lineLimit(1).accessibilityAddTraits(.isHeader).padding(.trailing, 56)
                    .padding(.horizontal, 24)
                if detail.seasons.count > 1 {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) { ForEach(detail.seasons, id: \.number) { chip($0.number) } }.padding(.horizontal, 24)
                    }
                }
                Spacer(minLength: 0)
                if refused {
                    Problem(title: seen.say("error.no_server"), action: seen.say("say.try_again")) { Task { await read() } }
                } else {
                    ScrollViewReader { reader in
                        ScrollView(.horizontal, showsIndicators: false) {
                            LazyHStack(alignment: .top, spacing: 14) {
                                ForEach(episodes ?? [], id: \.number) { card($0).id($0.number) }
                            }
                            .padding(.horizontal, 24)
                        }
                        .onChange(of: episodes?.map(\.number)) { _, numbers in
                            if season == playing.season, numbers?.contains(playing.episode) == true {
                                reader.scrollTo(playing.episode, anchor: .center)
                            }
                        }
                    }
                    .frame(maxHeight: 270)
                }
                Spacer(minLength: 0)
            }
            .padding(.top, 18)
        }
        .task(id: season) { await read() }
        .task(id: "\(detail.path) \(seen.active ?? "") \(seen.downloads == nil)") { keeps = await canSave(shell, seen, detail.title) }
    }

    private func chip(_ n: UInt32) -> some View {
        let on = n == season
        return Button { season = n } label: {
            Text(seen.say("title.season.number").fill("n", number(n)))
                .brand(15, on ? 700 : 500)
                .foregroundStyle(on ? Back : .white)
                .padding(.horizontal, 14)
                .frame(minHeight: 40)
                .background(on ? Color.white : Color.white.opacity(0.14), in: RoundedRectangle(cornerRadius: min(Corner.button, 20)))
        }
        .buttonStyle(Pressed())
        .saysItsWords(on: on)
    }

    private func card(_ episode: Episode) -> some View {
        let here = season == playing.season && episode.number == playing.episode
        return Button {
            close(here)
            guard !here else { return }
            shell.swap(watchAddress(detail.title, season, episode.number))
        } label: {
            VStack(alignment: .leading, spacing: 8) {
                Art(shell.pictures, images: episode.images, box: CGSize(width: 208, height: 117))
                    .frame(width: 208, height: 117)
                    .background(Plate)
                    .overlay { if !here { PlayDisc(size: 40) } }
                    .overlay(alignment: .bottom) {
                        if episode.percent > 0 { WatchedLine(percent: Int(episode.percent)).padding(6) }
                    }
                    .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                    .overlay { if here { RoundedRectangle(cornerRadius: Corner.card).strokeBorder(.white, lineWidth: 2) } }
                VStack(alignment: .leading, spacing: 2) {
                    Text("\(number(episode.number)). \(episode.name)").brand(15, 700).foregroundStyle(.white).lineLimit(2)
                    if episode.runtimeMin > 0 { Text(shortLength(seen.words, Int(episode.runtimeMin))).brand(13, 400).foregroundStyle(Muted) }
                }
                // Room for the arrow, which lies over the card as a control of its own.
                .padding(.trailing, keeps ? 48 : 0)
                .frame(minHeight: keeps ? 48 : 0, alignment: .top)
                if !episode.overview.isEmpty { Text(episode.overview).brand(13, 400).foregroundStyle(quietInk).lineLimit(3) }
            }
            .multilineTextAlignment(.leading)
            .frame(width: 208, alignment: .leading)
        }
        .buttonStyle(Pressed())
        .saysItsWords(on: here)
        .overlay(alignment: .topTrailing) {
            if keeps { SaveArrow(shell: shell, seen: seen, data: detail, season: season, episode: episode).padding(.top, 117 + 8) }
        }
    }

    private func read() async {
        refused = false
        episodes = nil
        let path = detail.title.rawValue.replacingOccurrences(of: ":", with: "/")
        let found = await shell.read("/v1/titles/\(path)/seasons/\(season)", as: Season.self)
        guard !Task.isCancelled else { return }
        episodes = found?.episodes
        refused = found == nil
    }
}
