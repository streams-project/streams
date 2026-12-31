import Contract
import Ports
import SurfacesShared
import SwiftUI
import UserNotifications

// A reminder, set for the morning a title arrives.
//
// Guarded by platform because `UNMutableNotificationContent`'s `title`, `body` and `sound` are not
// on tvOS, while `Package.swift:8` declares tvOS for the whole package - SwiftPM has no per-target
// platform list, so every target is offered to every platform the package names. Unguarded, this
// one file stopped the package compiling for tvOS at all, which is why no television test in this
// project had ever been run on a television (measured 2026-11-12: three errors, `'title' is
// unavailable in tvOS`, `'body'` and `'sound'`, all from the function below).
//
// The television keeps the two names and does nothing with them, rather than the call sites
// learning about platforms: a television does not set reminders, and no television screen reaches
// this file at all. Nothing about the phone changes.
#if os(tvOS)
private func scheduleNotification(titleKey: TitleKey, titleName: String, dateYmd: String) {}

private func cancelNotification(titleKey: TitleKey) {}
#else
private func scheduleNotification(titleKey: TitleKey, titleName: String, dateYmd: String) {
    let center = UNUserNotificationCenter.current()
    center.requestAuthorization(options: [.alert, .sound, .badge]) { granted, _ in
        guard granted else { return }
        let parts = dateYmd.split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return }
        var dateComponents = DateComponents()
        dateComponents.year = parts[0]
        dateComponents.month = parts[1]
        dateComponents.day = parts[2]
        dateComponents.hour = 9
        dateComponents.minute = 0

        let trigger = UNCalendarNotificationTrigger(dateMatching: dateComponents, repeats: false)
        let content = UNMutableNotificationContent()
        content.title = titleName
        content.sound = .default

        let request = UNNotificationRequest(identifier: titleKey.rawValue, content: content, trigger: trigger)
        center.add(request)
    }
}

private func cancelNotification(titleKey: TitleKey) {
    UNUserNotificationCenter.current().removePendingNotificationRequests(withIdentifiers: [titleKey.rawValue])
}
#endif

/// Asks the service for a word on the day a title arrives, and this device for one that morning.
@MainActor
func remind(_ shell: Shell, _ title: TitleKey, _ name: String, _ day: CalendarDay, _ on: Bool) {
    shell.act(.command(ActionCommand(command: .remind(CommandRemind(on: on, title: title)))))
    if on {
        scheduleNotification(titleKey: title, titleName: name, dateYmd: day.rawValue)
    } else {
        cancelNotification(titleKey: title)
    }
}

private enum TitleTab {
    case episodes
    case moreLikeThis
}

extension TitleDetail {
    var isSeries: Bool { title.rawValue.hasPrefix("tv:") }
    var path: String { title.path }
}

/// The side margin of the title page (reference: 10).
private let titleEdge: CGFloat = PhoneTokens.titleEdge

/// How tall the picture at the head of the page stands: 16 to 9 across a phone, and on a tablet no
/// more than half the page, so its play button is in view without a scroll.
private func headHigh(_ page: CGSize) -> CGFloat {
    page.width < 600 ? page.width * 9 / 16 : min(page.width * 9 / 16, page.height * 0.52)
}

/// The phone title page: the wide picture under the bar, the name, the facts, the white play button,
/// what it is about, the three things to do with it, then its episodes and titles like it
/// (reference: phone/00-netflix-phone-measurements.md and the owner's captures of 2026-10-11).
public struct Title: View {
    let shell: Shell
    let seen: Seen

    @Environment(Place.self) private var place: Place?
    @State private var selectedTab: TitleTab = .episodes
    @State private var saved = false
    @State private var reminded = false
    @State private var rating: Rating? = nil
    @State private var rateOpen = false
    @State private var watched: Int? = nil
    /// Whether the server lets it be kept on this device.
    @State private var keeps = false

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        // The page's own size, read at its root and handed to the parts of it whose pictures are
        // drawn in a share of it: a reader's content is built inside the same layout pass that
        // sized the reader, so a picture is asked for in the box it will really fill on its first
        // draw. A measure taken from a background arrives after that draw, which asks twice.
        GeometryReader { page in
            VStack(spacing: 0) {
                HStack(spacing: 0) {
                    Button { shell.back() } label: { Icon("icon_back", 24, tint: .white).frame(width: 48, height: 48) }
                        .buttonStyle(Pressed())
                        .padding(.leading, 4)
                        .says(seen.words["common.back"] ?? "")
                    Spacer()
                }
                .frame(height: topBarHeight)

                if let data = seen.detail, data.title == seen.route?.title {
                    content(data, page.size)
                        .onAppear { take(data) }
                        .onChange(of: data) { _, now in take(now) }
                        .task(id: "\(data.path) \(seen.active ?? "") \(seen.downloads == nil)") { keeps = await canSave(shell, seen, data.title) }
                } else if place?.refused(seen) ?? seen.offline {
                    Problem(
                        title: seen.words[seen.offline ? "problem.offline" : "problem-failed"] ?? "",
                        help: seen.offline ? seen.words["problem.offline.help"] ?? "" : "",
                        action: seen.words["problem.retry"] ?? ""
                    ) { if let title = seen.route?.title { shell.swap(titleAddress(title)) } }
                } else {
                    waiting(page.size)
                }
            }
            .environment(\.tileBox, tileBox(page.size.width))
        }
    }

    private func take(_ data: TitleDetail) {
        saved = data.inList
        reminded = data.reminderSet
        rating = data.hasRating ? data.rating : nil
        if !data.isSeries { selectedTab = .moreLikeThis }
        guard data.hasResume, data.resume.positionS > 0, !data.isSeries, data.runtimeMin > 0 else { return }
        watched = min(100, Int(data.resume.positionS) * 100 / (Int(data.runtimeMin) * 60))
    }

    private func content(_ data: TitleDetail, _ page: CGSize) -> some View {
        let words = seen.words
        return ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: 0) {
                // Decoration: the title is named, described and listed below it, so a reader that
                // announced the picture as well would say the same thing twice. `Art` marks itself.
                Art(shell.pictures, wide(data.images), box: CGSize(width: page.width, height: headHigh(page)))
                    .frame(width: page.width, height: headHigh(page))
                    .background(Plate)
                    .clipped()

                VStack(alignment: .leading, spacing: 0) {
                    Text(data.name)
                        .brand(PhoneTokens.titleNameSize, 700)
                        .foregroundStyle(.white)
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityAddTraits(.isHeader)
                    TitleFacts(data: data, words: words)
                        .padding(.top, PhoneTokens.titleFactsTop)
                    lead(data, words)
                    if !data.overview.isEmpty {
                        Synopsis(text: data.overview, words: words)
                            .padding(.top, PhoneTokens.titleSynopsisTop)
                    }
                    VStack(alignment: .leading, spacing: PhoneTokens.titleMadeByTop) { credits(data, words) }
                        .padding(.top, PhoneTokens.titleCreditsTop)
                    actions(data, words)
                        .padding(.top, PhoneTokens.titleActionsTop)
                        .padding(.leading, PhoneTokens.titleActionsStart)
                }
                .padding(.horizontal, titleEdge)
                .padding(.top, PhoneTokens.titleBodyTop)
                .frame(maxWidth: 840, alignment: .leading)

                Color.white.opacity(0.15).frame(height: 1).padding(.top, PhoneTokens.titleDividerTop)
                tabs(data, words)

                if data.isSeries && selectedTab == .episodes {
                    PhoneEpisodes(shell: shell, seen: seen, data: data, keeps: keeps).frame(maxWidth: 840, alignment: .leading)
                } else {
                    PhoneMoreLike(shell: shell, data: data, pageWide: page.width)
                }
                Color.clear.frame(height: barRoom)
            }
        }
    }

    /// What to do first: play it, go on with it, or be told when it arrives.
    @ViewBuilder
    private func lead(_ data: TitleDetail, _ words: [String: String]) -> some View {
        if data.hasAvailableFrom {
            let day = dayWords(data.availableFrom, seen.language, "dMMMM")
            if !day.isEmpty {
                Text((words["gate.coming"] ?? "").fill("date", day))
                    .brand(15, 600)
                    .foregroundStyle(.white)
                    .padding(.top, PhoneTokens.titleButtonTop)
            }
            WideButton(
                word: words[reminded ? "remind.set" : "remind.me"] ?? "", icon: reminded ? "icon_check" : "icon_bell",
                fill: reminded ? .white.opacity(0.16) : .white, ink: reminded ? .white : Back
            ) {
                reminded.toggle()
                remind(shell, data.title, data.name, data.availableFrom, reminded)
            }
            .padding(.top, PhoneTokens.titleButtonGap)
        } else {
            let episode = data.hasResume && data.resume.hasEpisode ? data.resume.episode : nil
            let word = episode.map { (words["title.continue_episode"] ?? "").fill("n", $0.episode) }
                ?? words[watched != nil ? "title.resume" : "common.play"] ?? ""
            if let watched { WatchedLine(percent: watched).padding(.top, 8).decoration() }
            WideButton(word: word, icon: "icon_play", fill: .white, ink: Back) { playTitle(shell, data) }
                .padding(.top, PhoneTokens.titleButtonTop)
            if keeps { SaveButton(shell: shell, seen: seen, data: data).padding(.top, PhoneTokens.titleButtonGap) }
        }
    }

    /// Who is in it and who made it, with a way to a page that holds the rest of what is known
    /// about it. A title with no cast sent says its kinds on that line instead.
    @ViewBuilder
    private func credits(_ data: TitleDetail, _ words: [String: String]) -> some View {
        let kinds = data.genres.prefix(3).joined(separator: ", ")
        let cast = data.cast.prefix(3).joined(separator: ", ")
        let starring = words["title.starring"] ?? ""
        let first = cast.isEmpty ? kinds : starring.fill("names", cast)
        if !first.isEmpty {
            let moreLabel = (words["common.more"] ?? "").replacingOccurrences(of: " ", with: "\u{00A0}")
            Button { place?.show { TitleMore(data: data, words: words) } } label: {
                ((cast.isEmpty ? Text(kinds).font(BrandFont.of(PhoneTokens.titleCreditsSize, 400)) : credit(starring, cast)).foregroundColor(Muted)
                    + Text(" " + moreLabel).font(BrandFont.of(PhoneTokens.titleCreditsSize, 500)).foregroundColor(.white))
                    .lineSpacing(2)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, minHeight: PhoneTokens.titleCreditsLine, alignment: .leading)
            }
            .buttonStyle(Pressed())
            .says(first, state: words["say.show_more"] ?? "")
        }
        if !data.madeBy.isEmpty {
            credit(words[data.isSeries ? "title.created_by" : "title.directed_by"] ?? "", data.madeBy.joined(separator: ", "))
                .foregroundStyle(Muted)
                .frame(maxWidth: .infinity, minHeight: PhoneTokens.titleCreditsLine, alignment: .leading)
        }
    }

    /// A credit's line, "Starring: {names}", with everything but the names bold.
    private func credit(_ line: String, _ names: String) -> Text {
        let part = line.components(separatedBy: "{names}")
        let bold = BrandFont.of(14, 700)
        return Text(part[0]).font(bold) + Text("\u{2068}\(names)\u{2069}").font(BrandFont.of(14, 400))
            + Text(part.count > 1 ? part[1] : "").font(bold)
    }

    private func actions(_ data: TitleDetail, _ words: [String: String]) -> some View {
        HStack(alignment: .top, spacing: 8) {
            Button {
                saved.toggle()
                list(shell, data.title, saved)
            } label: { TitleAct(icon: saved ? "icon_check" : "icon_plus", word: words["list.add"] ?? "") }
                .buttonStyle(Pressed())
                .saysItsWords(on: saved)

            Button { withAnimation(.easeOut(duration: 0.18)) { rateOpen.toggle() } } label: {
                TitleAct(icon: rateIcon, word: words["title.rate"] ?? "")
            }
            .buttonStyle(Pressed())
            // The thumb above the word changes to show the rating already given, which says nothing
            // a person listening can hear, so the rating is read as the state.
            .saysItsWords(state: rateWord(rating, words))
            .overlay(alignment: .top) {
                if rateOpen {
                    RatePlate(rating: rating, words: words) { next in
                        rating = next
                        rate(shell, data.title, next)
                        withAnimation(.easeIn(duration: 0.15)) { rateOpen = false }
                    }
                    .fixedSize()
                    .offset(y: -58)
                    .transition(.scale(scale: 0.8, anchor: .bottom).combined(with: .opacity))
                }
            }
            .zIndex(1)

            ShareTitle(server: seen.server, title: data.title, name: data.name, says: words["title.share"] ?? "") {
                TitleAct(icon: "icon_share", word: words["title.share"] ?? "")
            }
        }
    }

    private var rateIcon: String {
        RatingChoice.all.first { $0.rating == rating }.map { $0.icon + "_filled" } ?? "icon_thumb_up"
    }

    private func tabs(_ data: TitleDetail, _ words: [String: String]) -> some View {
        HStack(spacing: 0) {
            if data.isSeries {
                TitleTabButton(word: words["title.episodes"] ?? "", chosen: selectedTab == .episodes) { selectedTab = .episodes }
            }
            if !data.moreLikeThis.isEmpty {
                TitleTabButton(word: words["title.more_like"] ?? "", chosen: selectedTab == .moreLikeThis) { selectedTab = .moreLikeThis }
            }
        }
        .padding(.horizontal, titleEdge)
    }

    private func waiting(_ page: CGSize) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Plate.frame(width: page.width, height: headHigh(page))
            Group {
                RoundedRectangle(cornerRadius: Corner.card).fill(Plate).frame(width: 220, height: 28)
                RoundedRectangle(cornerRadius: min(Corner.button, 24)).fill(Plate).frame(maxWidth: 820).frame(height: 48)
                RoundedRectangle(cornerRadius: Corner.card).fill(Plate).frame(maxWidth: 820).frame(height: 62)
            }
            .padding(.horizontal, titleEdge)
            Spacer(minLength: 0)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(seen.words["say.loading"] ?? "")
    }
}

/// A length as the phone reference writes it: 1h 58m.
@MainActor
func shortLength(_ words: [String: String], _ minutes: Int) -> String {
    minutes < 60
        ? (words["title.length.minutes"] ?? "").fill("m", minutes)
        : (words["title.length.hours"] ?? "").fill("h", minutes / 60).fill("m", minutes % 60)
}

/// The line of facts under a title's name: its year, its age ticket, how much of it there is.
struct TitleFacts: View {
    let data: TitleDetail
    let words: [String: String]

    var body: some View {
        HStack(spacing: PhoneTokens.titleFactsGap) {
            if data.hasYear { fact(number(data.year)) }
            if data.hasAge { AgeTicket(data.age, size: PhoneTokens.titleAgeSize) }
            if !data.seasons.isEmpty {
                fact(words.counted("title.season", data.seasons.count))
            } else if data.runtimeMin > 0 {
                fact(shortLength(words, Int(data.runtimeMin)))
            }
        }
    }

    private func fact(_ word: String) -> some View {
        Text(word).brand(PhoneTokens.titleFactsSize, 400).foregroundStyle(Muted).lineLimit(1)
    }
}

/// What a title is about: three lines, and all of it at a tap when there is more.
private struct Synopsis: View {
    let text: String
    let words: [String: String]
    @State private var open = false
    @State private var cut = false

    var body: some View {
        Text(text)
            .brand(16, 400)
            .lineSpacing(1.5)
            .foregroundStyle(.white)
            .lineLimit(open ? nil : 3)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background {
                // Whether three lines hold all of it, asked of the text itself at this size.
                ViewThatFits(in: .vertical) {
                    Text(text).brand(16, 400).lineSpacing(1.5).fixedSize(horizontal: false, vertical: true).hidden().onAppear { cut = false }
                    Color.clear.onAppear { cut = true }
                }
                .accessibilityHidden(true)
            }
            .contentShape(Rectangle())
            .onTapGesture { if cut || open { withAnimation(.easeInOut(duration: 0.2)) { open.toggle() } } }
            .modifier(TapsForMore(label: text, state: cut || open ? words[open ? "say.show_less" : "say.show_more"] ?? "" : ""))
    }
}

/// One of the three things to do with a title: a picture over its word (reference: 96 wide).
private struct TitleAct: View {
    let icon: String
    let word: String

    var body: some View {
        VStack(spacing: PhoneTokens.titleActionIconGap) {
            Icon(icon, PhoneTokens.titleActionIcon, tint: .white)
            Text(word).brand(PhoneTokens.titleActionTextSize, 400).foregroundStyle(Muted).lineLimit(2).minimumScaleFactor(0.8).multilineTextAlignment(.center)
        }
        .frame(width: PhoneTokens.titleActionWidth)
        .padding(.vertical, 4)
    }
}

/// The three ratings on a plate over the Rate button; the one already given is filled in.
private struct RatePlate: View {
    let rating: Rating?
    let words: [String: String]
    let pick: (Rating?) -> Void

    var body: some View {
        HStack(spacing: 4) {
            ForEach(RatingChoice.all) { choice in
                let on = rating == choice.rating
                Button { pick(on ? nil : choice.rating) } label: {
                    Icon(on ? choice.icon + "_filled" : choice.icon, 24, tint: .white).frame(width: 48, height: 48)
                }
                .buttonStyle(Pressed())
                .says(words[choice.word] ?? "", on: on)
            }
        }
        .padding(.horizontal, 6)
        .background(Raised, in: RoundedRectangle(cornerRadius: min(Corner.button, 24)))
        .overlay(RoundedRectangle(cornerRadius: min(Corner.button, 24)).strokeBorder(hairline, lineWidth: 1))
    }
}

/// One of the page's tabs: its word under a bar of the brand's colour when it is the one in view
/// (reference: 48 high, the bar 4).
struct TitleTabButton: View {
    let word: String
    let chosen: Bool
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            Text(word)
                .brand(15, 700)
                .foregroundStyle(chosen ? .white : quietInk)
                .lineLimit(1)
                .minimumScaleFactor(0.7)
                .padding(.horizontal, 12)
                .frame(height: grown(48))
                .overlay(alignment: .top) { if chosen { Accent.frame(height: 4) } }
        }
        .buttonStyle(Pressed())
        .saysItsWords(on: chosen)
    }
}

/// The rest of what is known about a title, on a page of its own (reference: centred lists under
/// bold headings, a round cross at the top's end). Rows are 39
/// apart, a heading 57 under the list before it and 48 over its own.
private struct TitleMore: View {
    let data: TitleDetail
    let words: [String: String]
    @Environment(Place.self) private var place: Place?

    var body: some View {
        VStack(spacing: 0) {
            ZStack {
                Text(data.name).brand(20, 700).foregroundStyle(.white).lineLimit(1).padding(.horizontal, 48).accessibilityAddTraits(.isHeader)
                RoundClose(says: words["say.close"] ?? "") { place?.close() }.frame(maxWidth: .infinity, alignment: .trailing)
            }
            .padding(.horizontal, 6)
            .frame(height: grown(56))
            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: 0) {
                    if !data.cast.isEmpty { part("title.cast") { names(data.cast) } }
                    if !data.madeBy.isEmpty { part(data.isSeries ? "title.creator" : "title.director") { names(data.madeBy) } }
                    if data.hasAge { part("title.age_rating") { AgeTicket(data.age, size: 15).frame(minHeight: grown(39)) } }
                    if !data.genres.isEmpty { part("title.genres") { names(data.genres) } }
                }
                .frame(maxWidth: 560)
                .padding([.horizontal, .bottom], 24)
                .frame(maxWidth: .infinity)
            }
        }
        .background(sheetFill.ignoresSafeArea())
    }

    private func part(_ key: String, @ViewBuilder _ inside: () -> some View) -> some View {
        VStack(spacing: 0) {
            Text(words[key] ?? "").brand(20, 700).foregroundStyle(.white).accessibilityAddTraits(.isHeader)
                .frame(minHeight: grown(39)).padding(.top, 18).padding(.bottom, 9)
            inside()
        }
    }

    private func names(_ all: [String]) -> some View {
        ForEach(all, id: \.self) { Text($0).brand(17, 400).foregroundStyle(Muted).multilineTextAlignment(.center).frame(minHeight: grown(39)) }
    }
}

/// What a rating already given is heard as, after the Rate control's own word. The three names are
/// the player's, so the phone and the television call a rating the same thing.
///
/// `Rating` is a `RawRepresentable` struct on the wire, not a closed set, so this is a lookup and
/// not a switch: a rating the contract gains later reads as nothing here rather than failing to
/// build, and the gap shows up as a silent state in the tests.
@MainActor
private func rateWord(_ rating: Rating?, _ words: [String: String]) -> String {
    guard let rating else { return "" }
    let keys: [Rating: String] = [.down: "player.down", .up: "player.up", .love: "player.love"]
    return keys[rating].flatMap { words[$0] } ?? ""
}

/// A block of prose that opens out when it is tapped, and is only prose when there is nothing more
/// to show. `state` is what a tap would do, from `strings/` (`say.show_more`, `say.show_less`); an
/// empty one leaves the block as text a reader walks rather than a button that does nothing.
private struct TapsForMore: ViewModifier {
    let label: String
    let state: String

    func body(content: Content) -> some View {
        if state.isEmpty {
            content
        } else {
            content.says(label, state: state)
        }
    }
}

/// The episodes of one season, under a chip that opens the list of seasons.
struct PhoneEpisodes: View {
    let shell: Shell
    let seen: Seen
    let data: TitleDetail
    var keeps = false

    @Environment(Place.self) private var place: Place?
    @State private var chosen: UInt32? = nil
    @State private var episodes: [Episode]? = nil
    @State private var failed = false

    private var season: UInt32 {
        chosen ?? (data.hasResume && data.resume.hasEpisode ? data.resume.episode.season : data.seasons.first?.number ?? 1)
    }

    var body: some View {
        let words = seen.words
        let name = (words["title.season.number"] ?? "").fill("n", season)

        VStack(alignment: .leading, spacing: 0) {
            if data.seasons.count > 1 {
                Button {
                    place?.show { SeasonPicker(seasons: data.seasons, chosen: season, words: words) { chosen = $0 } }
                } label: {
                    HStack(spacing: PhoneTokens.seasonChipGap) {
                        Text(name).brand(PhoneTokens.seasonChipTextSize, 700).foregroundStyle(.white)
                        Icon("icon_caret_down", 16, tint: .white)
                    }
                    .padding(.horizontal, PhoneTokens.seasonChipPadX)
                    .frame(height: grown(PhoneTokens.seasonChipHeight))
                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.chip))
                }
                .buttonStyle(Pressed())
                .padding(.vertical, PhoneTokens.seasonChipMarginY)
                // The caret is the only thing saying there are other seasons to pick from, so the
                // chip says what it opens.
                .says(words["say.season_pick"] ?? name, state: name)
            } else {
                Text(name).brand(PhoneTokens.seasonChipTextSize, 700).foregroundStyle(.white)
                    .padding(.vertical, PhoneTokens.seasonChipMarginY)
            }

            if let episodes {
                LazyVStack(alignment: .leading, spacing: PhoneTokens.episodeGap) {
                    ForEach(episodes, id: \.number) { episode in
                        PhoneEpisodeRow(episode: episode, seasonNumber: Int(season), dataPath: data.path, shell: shell, room: keeps ? 48 : 0)
                            .overlay(alignment: .topTrailing) {
                                if keeps {
                                    // Its own control, beside the row and not inside it: a button in a button is heard as one.
                                    SaveArrow(shell: shell, seen: seen, data: data, season: season, episode: episode).padding(.top, 16)
                                }
                            }
                    }
                }
            } else if failed {
                Problem(title: words["problem-failed"] ?? "", action: words["problem.retry"] ?? "") { Task { await read() } }
                    .frame(height: 180)
            } else {
                VStack(alignment: .leading, spacing: 22) {
                    ForEach(0..<3, id: \.self) { _ in
                        HStack(spacing: 12) {
                            RoundedRectangle(cornerRadius: Corner.card).fill(Plate).frame(width: 130, height: 80)
                            RoundedRectangle(cornerRadius: Corner.card).fill(Plate).frame(width: 150, height: 16)
                        }
                    }
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(words["say.loading"] ?? "")
            }
        }
        .padding(.horizontal, titleEdge)
        .task(id: "\(data.path)-\(season)") { await read() }
    }

    private func read() async {
        failed = false
        episodes = nil
        if let answer = await shell.read("/v1/titles/\(data.path)/seasons/\(season)", as: Season.self) {
            episodes = answer.episodes
        } else if !Task.isCancelled {
            failed = true
        }
    }
}

/// One episode: its picture with the triangle that plays it, its number, name and length, and what
/// happens in it (reference: the picture 130 x 80, the words under both).
private struct PhoneEpisodeRow: View {
    let episode: Episode
    let seasonNumber: Int
    let dataPath: String
    let shell: Shell
    /// What the row leaves free at its end for a control of its own.
    var room: CGFloat = 0

    var body: some View {
        Button {
            shell.go("\(Address.watch)\(dataPath)/\(seasonNumber)/\(episode.number)")
        } label: {
            VStack(alignment: .leading, spacing: PhoneTokens.episodeOverviewTop) {
                HStack(alignment: .center, spacing: PhoneTokens.episodeRowGap) {
                    Art(shell.pictures, images: episode.images, box: CGSize(width: PhoneTokens.episodeThumbWidth, height: PhoneTokens.episodeThumbHeight))
                        .frame(width: PhoneTokens.episodeThumbWidth, height: PhoneTokens.episodeThumbHeight)
                        .background(Plate)
                        .overlay { PlayDisc(size: PhoneTokens.episodePlayRing, iconSize: PhoneTokens.episodePlayIcon) }
                        .overlay(alignment: .bottom) {
                            if episode.percent > 0 { WatchedLine(percent: Int(episode.percent)).padding(.horizontal, 4).padding(.bottom, 4) }
                        }
                        .clipShape(RoundedRectangle(cornerRadius: Corner.card))

                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(number(episode.number)). \(episode.name)")
                            .brand(PhoneTokens.episodeTitleSize, 700)
                            .foregroundStyle(.white)
                            .lineLimit(2)
                            .multilineTextAlignment(.leading)
                        if episode.runtimeMin > 0 {
                            Text(shortLength(shell.seen.words, Int(episode.runtimeMin))).brand(PhoneTokens.episodeLengthSize, 400).foregroundStyle(Muted)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.trailing, room)
                }
                if !episode.overview.isEmpty {
                    Text(episode.overview)
                        .brand(PhoneTokens.episodeOverviewSize, 400)
                        .lineSpacing(1.5)
                        .foregroundStyle(Muted)
                        .lineLimit(4)
                        .multilineTextAlignment(.leading)
                }
            }
        }
        .buttonStyle(Pressed())
        // The row draws the episode's number, name, length and story: all of it words already, so
        // the row gathers them. The bar across the foot of the picture is how far through it the
        // viewer is, and it is the one thing here a person listening cannot see at all.
        .saysItsWords(state: watchedWord(episode.hasPercent ? Int(episode.percent) : nil, shell.seen.words))
    }
}

/// How far through an episode the viewer is, in words, or nothing for one not started. Read after
/// the row's own words.
///
/// `say.watched_percent` - "{percent}% watched" - landed in all eighteen languages on 2026-11-12
/// and is what this reads. The key that already existed, `say.watched`, is "{title}, {percent}%
/// watched" and names the title as well: on a row that already draws the episode's number and its
/// name that would say the name twice. Emptying its `{title}` and trimming what was left was
/// rejected, and the Arabic is why: there `say.watched` ends in منه, "of it", masculine, while an
/// episode is الحلقة, feminine, so a trimmed pattern would have produced a sentence that does not
/// agree. The new key carries no pronoun at all. Cutting a translated pattern apart in code is
/// never the answer; a key of its own is.
@MainActor
private func watchedWord(_ percent: Int?, _ words: [String: String]) -> String {
    guard let percent, percent > 0 else { return "" }
    return (words["say.watched_percent"] ?? "").fill("percent", percent)
}

/// The seasons, one under another over the darkened page, and a round white way out (reference: names
/// 52 apart, the chosen one larger and white, the cross 64 across at the foot).
private struct SeasonPicker: View {
    let seasons: [SeasonSummary]
    let chosen: UInt32
    let words: [String: String]
    let pick: (UInt32) -> Void
    @Environment(Place.self) private var place: Place?

    var body: some View {
        GeometryReader { page in
            ScrollViewReader { reader in
                ScrollView(.vertical, showsIndicators: false) {
                    VStack(spacing: 0) {
                        ForEach(seasons, id: \.number) { season in
                            let on = season.number == chosen
                            Button {
                                pick(season.number)
                                place?.close()
                            } label: {
                                Text((words["title.season.number"] ?? "").fill("n", season.number))
                                    .brand(on ? 22 : 18, on ? 700 : 400)
                                    .foregroundStyle(on ? .white : Muted)
                                    .frame(maxWidth: .infinity, minHeight: 52)
                            }
                            .buttonStyle(Pressed())
                            // The one showing is drawn larger, bolder and whiter, none of which can
                            // be heard, so the line says it is the chosen one.
                            .saysItsWords(on: on)
                            .id(season.number)
                        }
                    }
                    .padding(.vertical, 110)
                    .frame(maxWidth: .infinity, minHeight: page.size.height)
                }
                .onAppear { reader.scrollTo(chosen, anchor: .center) }
            }
        }
        .background(Color.black.opacity(0.6).ignoresSafeArea())
        .overlay(alignment: .bottom) {
            RoundClose(says: words["say.close"] ?? "", size: 64, fill: .white, ink: Back) { place?.close() }.padding(.bottom, 20)
        }
    }
}

/// How far apart the tiles of the more like this grid sit, and from the page's sides.
private let moreLikeGap: CGFloat = 8
private let moreLikeEdge: CGFloat = 10

/// How many tiles a row of that grid holds: three on a phone, and on a tablet as many as keep the
/// tile the size its rows draw it.
private func moreLikeColumns(_ pageWide: CGFloat) -> Int {
    guard pageWide.isFinite, pageWide >= 600 else { return 3 }
    return max(4, Int(((pageWide - 2 * moreLikeEdge + moreLikeGap) / (tileBox(pageWide).width + moreLikeGap)).rounded()))
}

/// The box one cell of that grid is drawn in, worked out from the page's width.
///
/// The columns are `.flexible()`, so a cell is what is left of the page after its two margins and
/// the gaps, divided by how many there are. It is written here rather than guessed at the draw site
/// because the picture inside the cell has to ask the port for the box it will really fill. On the
/// reference phone of 393 points it gives 119 by 166.6, which is the tile size the rest of this
/// surface draws.
///
/// A page of no width is a view not yet in a window. The phone's own tile is the answer there: it is
/// the smallest the cell is ever drawn, and a box asked too small is the one mistake with no second
/// chance, so the one case it can be wrong in is the one that costs memory rather than sharpness.
private func moreLikeCell(_ pageWide: CGFloat) -> CGSize {
    let columns = CGFloat(moreLikeColumns(pageWide))
    let wide = (pageWide - 2 * moreLikeEdge - (columns - 1) * moreLikeGap) / columns
    guard pageWide.isFinite, wide > 0 else { return CGSize(width: tileWide, height: tileHigh) }
    return CGSize(width: wide, height: wide * tileHigh / tileWide)
}

/// Titles like this one: a grid of tall tiles.
struct PhoneMoreLike: View {
    let shell: Shell
    let data: TitleDetail
    /// What the page around this grid is drawn in, from the reader at `Title`'s root. A cell is a
    /// share of it, and the share is what each poster is asked for.
    let pageWide: CGFloat

    var body: some View {
        let cell = moreLikeCell(pageWide)
        let columns = Array(repeating: GridItem(.flexible(), spacing: moreLikeGap), count: moreLikeColumns(pageWide))

        LazyVGrid(columns: columns, spacing: moreLikeGap) {
            ForEach(data.moreLikeThis, id: \.title.rawValue) { tile in
                TileCard(pictures: shell.pictures, tile: tile, rank: tile.badges.first { $0.hasRank }.map { Int($0.rank) }, words: shell.seen.words) {
                    shell.go(titleAddress(tile.title))
                }
            }
        }
        .environment(\.tileBox, cell)
        .padding(.horizontal, moreLikeEdge)
        .padding(.vertical, 12)
    }
}
