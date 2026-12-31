import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The word on the first button, which says what pressing it will do. Lifted from
/// `SurfacesTV/title/TitlePage.swift`, where the rule was worked out: it is a question about the
/// contract -- film or series, resumed or not -- and the answer is the same whatever is being
/// looked at or pressed.
@MainActor
private func playWord(_ data: TitleDetail, _ seen: Seen) -> String {
    let resume = data.hasResume ? data.resume : nil
    let episode = resume.flatMap { $0.hasEpisode ? $0.episode : nil }
    let key: String
    if !data.isSeries {
        key = resume != nil ? "title.resume" : "common.play"
    } else if episode != nil && (resume.map { Int($0.positionS) } ?? 0) > 0 {
        key = "title.continue_episode"
    } else {
        key = "title.play_episode"
    }
    return seen.say(key).fill("n", episode?.episode ?? 1)
}

/// The three things a viewer can say about a title.

/// Where a line of the page's menu leads on the page itself.
private enum Part: Hashable { case top, episodes, more }

/// A title's own page. Its first screen is the television's: the picture behind, the lettering,
/// the facts, the story and a list of things to do. What the television opens as two further pages
/// stands below it here, as a page in a window can be scrolled, and the lines lead down to it.
struct TitlePage: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @State private var saved = false
    @State private var rating: Rating?
    @State private var reminded = false
    @State private var shown: TitleKey?
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            if let data = seen.detail, data.title == seen.route?.title {
                full(data, page)
                    .id(data.title)
                    .onChange(of: data.title, initial: true) { _, now in
                        guard shown != now else { return }
                        shown = now
                        rating = data.hasRating ? data.rating : nil
                        saved = data.inList
                        reminded = data.reminderSet
                    }
            } else {
                VStack(spacing: 20) {
                    if !seen.offline { ProgressView().decoration() }
                    Text(seen.say(seen.offline ? "error.no_server" : "say.loading"))
                        .brand(page.of(30)).foregroundStyle(Muted)
                    Pill(word: seen.say("common.back"), icon: "icon_back", first: true, page: page) { shell.back() }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }

    private func full(_ data: TitleDetail, _ page: Page) -> some SwiftUI.View {
        ScrollViewReader { scroll in
            ScrollView {
                VStack(alignment: .leading, spacing: page.of(60)) {
                    Summary(
                        shell: shell, seen: seen, data: data, page: page, saved: saved, rating: rating, reminded: reminded,
                        play: { play(data) },
                        down: { part in withAnimation(still ? nil : .easeInOut(duration: 0.35)) { scroll.scrollTo(part, anchor: .top) } },
                        list: {
                            saved.toggle()
                            shell.act(.command(ActionCommand(command: .list(CommandList(inList: saved, title: data.title)))))
                        },
                        rate: { picked in
                            rating = rating == picked ? nil : picked
                            shell.act(.command(ActionCommand(command: .rate(CommandRate(rating: rating, title: data.title)))))
                        },
                        remind: {
                            reminded.toggle()
                            shell.act(.command(ActionCommand(command: .remind(CommandRemind(on: reminded, title: data.title)))))
                        }
                    )
                    .id(Part.top)
                    if !data.seasons.isEmpty {
                        VStack(alignment: .leading, spacing: 20) {
                            sectionHead(data, seen.say("title.episodes"), page)
                            Episodes(shell: shell, seen: seen, data: data, page: page)
                        }
                        .id(Part.episodes)
                    }
                    if !data.moreLikeThis.isEmpty {
                        VStack(alignment: .leading, spacing: 20) {
                            sectionHead(data, seen.say("title.more_like"), page)
                            TileGrid(pictures: shell.pictures, tiles: data.moreLikeThis, words: seen.words, page: page) {
                                shell.go(titleAddress($0))
                            }
                        }
                        .frame(minHeight: page.height - page.edge, alignment: .topLeading)
                        .id(Part.more)
                    }
                }
                .padding(.bottom, page.edge)
            }
            .scrollIndicators(.hidden)
        }
    }

    // The summary has scrolled out of view when a menu choice lands here.
    private func sectionHead(_ data: TitleDetail, _ heading: String, _ page: Page) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 8) {
            Text(data.name).brand(page.of(48), 700).foregroundStyle(Ink)
                .accessibilityAddTraits(.isHeader)
            Facts(data, seen.words, page: page)
            Text(heading).brand(page.of(32), 700).foregroundStyle(Ink)
                .padding(.top, 12)
                .accessibilityAddTraits(.isHeader)
        }
        .padding(.horizontal, page.edge)
        .padding(.top, 24)
    }

    private struct Summary: SwiftUI.View {
        let shell: Shell
        let seen: Seen
        let data: TitleDetail
        let page: Page
        let saved: Bool
        let rating: Rating?
        let reminded: Bool
        let play: () -> Void
        let down: (Part) -> Void
        let list: () -> Void
        let rate: (Rating) -> Void
        let remind: () -> Void

        var body: some SwiftUI.View {
            let wide = page.story
            VStack(alignment: .leading, spacing: 0) {
                RoundButton(icon: "icon_back", says: seen.say("common.back")) { shell.back() }
                    .padding(.bottom, 12)
                TitleWords(pictures: shell.pictures, data: data, words: seen.words, rtl: seen.rtl, wide: wide, page: page)
                TitleActions(
                    data: data, words: seen.words, playing: playWord(data, seen), rating: rating, saved: saved, reminded: reminded,
                    page: page, rate: rate, play: play, episodes: { down(.episodes) }, more: { down(.more) }, list: list, remind: remind
                )
            }
            .padding(.horizontal, page.edge)
            .padding(.top, 16)
            .padding(.bottom, 24)
            .frame(maxWidth: .infinity, minHeight: page.height, alignment: .topLeading)
            .background(alignment: .top) { TitleBackdrop(pictures: shell.pictures, data: data, page: page) }
        }
    }

    private func play(_ data: TitleDetail) {
        if !data.isSeries { return shell.go(Address.watch + data.path) }
        if data.hasResume, data.resume.hasEpisode {
            let next = data.resume.episode
            return shell.go("\(Address.watch)\(data.path)/\(next.season)/\(next.episode)")
        }
        let number = data.seasons.first?.number ?? 1
        Task {
            let season = await shell.read("/v1/titles/\(data.path)/seasons/\(number)")
                .flatMap { try? Season(serializedBytes: $0) }
            shell.go("\(Address.watch)\(data.path)/\(number)/\(season?.episodes.first?.number ?? 1)")
        }
    }
}

/// The title's clean picture over the whole of the first screen, dark where the words stand.
struct TitleBackdrop: SwiftUI.View {
    let pictures: Pictures
    let data: TitleDetail
    let page: Page
    @Environment(\.displayScale) private var scale

    var body: some SwiftUI.View {
        let box = CGSize(width: page.width, height: page.height)
        ZStack {
            Art(pictures, wide(data.images, pixels: pictureWidth(box.width, scale)), box: box, hold: 0)
            TitleShade(page: page)
        }
        .frame(width: page.width, height: page.height)
        .clipped()
        .decoration()
    }
}

/// The shade over a title's picture: under the words from the side they stand on, under the way
/// back at the top, and into the page ground at the foot.
struct TitleShade: SwiftUI.View {
    let page: Page

    var body: some SwiftUI.View {
        ZStack {
            LinearGradient(
                stops: [.init(color: Back.opacity(0.55), location: 0), .init(color: Back.opacity(0), location: 0.18)],
                startPoint: .top, endPoint: .bottom
            )
            LinearGradient(
                stops: underWords(to: (page.edge + page.story) / max(page.width, 1), clear: page.narrow ? 0.45 : 0),
                startPoint: .leading, endPoint: .trailing
            )
            .flipsForRightToLeftLayoutDirection(true)
            LinearGradient(
                stops: [.init(color: Back.opacity(0), location: 0.48), .init(color: Back.opacity(0.84), location: 0.85), .init(color: Back, location: 1)],
                startPoint: .top, endPoint: .bottom
            )
        }
    }
}

/// Lettering, facts, story and credits, in the television's order.
struct TitleWords: SwiftUI.View {
    let pictures: Pictures
    let data: TitleDetail
    let words: [String: String]
    let rtl: Bool
    let wide: CGFloat
    let page: Page

    var body: some SwiftUI.View {
        let coming = comingWords(data, words)
        VStack(alignment: .leading, spacing: page.of(18)) {
            Lettering(
                pictures: pictures, images: data.images, name: data.name,
                box: CGSize(width: min(page.of(600), wide), height: page.of(170)), size: page.of(70)
            )
            .accessibilityAddTraits(.isHeader)
            Facts(data, words, page: page)
            if !coming.isEmpty {
                Text(coming).brand(page.of(26), 700).foregroundStyle(Ink)
            }
            Text(data.overview)
                .brand(page.of(28)).lines(page.of(28), page.of(38))
                .foregroundStyle(Ink.opacity(0.85))
                .lineLimit(4)
                .frame(maxWidth: wide, alignment: .leading)
            VStack(alignment: .leading, spacing: 4) {
                ForEach(Array(credits(data, words, rtl: rtl).enumerated()), id: \.offset) { _, line in
                    Text(line).brand(max(page.of(22), 14)).foregroundStyle(InkSoft)
                        .shadow(color: Back.opacity(0.6), radius: 4)
                        .lineLimit(1)
                }
            }
            .frame(maxWidth: wide, alignment: .leading)
        }
    }
}

/// The thumbs, and the list of things to do under them.
struct TitleActions: SwiftUI.View {
    let data: TitleDetail
    let words: [String: String]
    let playing: String
    let rating: Rating?
    let saved: Bool
    let reminded: Bool
    let page: Page
    let rate: (Rating) -> Void
    let play: () -> Void
    let episodes: () -> Void
    let more: () -> Void
    let list: () -> Void
    let remind: () -> Void

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 0) {
            Reactions(words: words, chosen: rating, pick: rate)
                .padding(.leading, page.of(32) + page.of(17) - Reach.target / 2)
                .padding(.vertical, 10)
            TitleMenu(
                data: data, words: words, playing: playing, saved: saved, reminded: reminded, page: page,
                play: play, episodes: episodes, more: more, list: list, remind: remind
            )
            .frame(width: min(max(page.of(570), 340), page.inner))
        }
    }
}

struct TitleMenu: SwiftUI.View {
    let data: TitleDetail
    let words: [String: String]
    let playing: String
    let saved: Bool
    let reminded: Bool
    let page: Page
    let play: () -> Void
    let episodes: () -> Void
    let more: () -> Void
    let list: () -> Void
    let remind: () -> Void

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 0) {
            MenuLine(word: playing, icon: "icon_play", first: true, page: page, act: play)
            if !data.seasons.isEmpty {
                MenuLine(word: words["title.episodes_more"] ?? "", icon: "icon_episodes", page: page, act: episodes)
            }
            if !data.moreLikeThis.isEmpty {
                MenuLine(word: words["title.more_like"] ?? "", icon: "icon_grid", page: page, act: more)
            }
            MenuLine(word: words[saved ? "list.added" : "list.add"] ?? "", icon: saved ? "icon_check" : "icon_plus", page: page, act: list)
            if data.hasAvailableFrom {
                MenuLine(word: words[reminded ? "remind.set" : "remind.me"] ?? "", icon: reminded ? "icon_check" : "icon_bell", page: page, act: remind)
            }
        }
    }
}
