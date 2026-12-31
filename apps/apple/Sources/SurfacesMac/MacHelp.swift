import Contract
import Ports
import SurfacesShared
import SwiftUI

enum MacHelpPage: Equatable {
    case home, results(String), article(String), policy(String)

    func path(language: String) -> String {
        func encoded(_ value: String) -> String {
            value.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-_"))) ?? ""
        }
        let path: String
        switch self {
        case .home: path = "/v1/help"
        case .results(let query): path = "/v1/help/search?q=" + encoded(query)
        case .article(let slug): path = "/v1/help/articles/" + encoded(slug)
        case .policy(let id): path = "/v1/help/policies/" + encoded(id)
        }
        return language.isEmpty ? path : path + (path.contains("?") ? "&" : "?") + "lang=" + encoded(language)
    }
}

/// Help: the centre's list of articles, one article, one policy, and what a search found. These are the
/// web's own pages (`apps/web/src/surfaces/help.rs`), number for number, in the account pages' cards.
struct MacHelpView: SwiftUI.View {
    /// The most the column is, and what is between two parts of it.
    private static let column: CGFloat = 880
    private static let between: CGFloat = 24

    let shell: Shell
    let seen: Seen
    @State private var query = ""
    /// The pages opened over the first one, the last of them in view.
    @State private var opened: [MacHelpPage] = []
    @State private var home: HelpHome?
    @State private var off = false
    @State private var found: HelpResults?
    @State private var reading: (title: String, updated: String, sections: [HelpSection], related: [Contract.HelpLink])?
    @State private var missing = false
    @State private var unfolded: Set<Int> = []
    @State private var hello: Hello?
    @State private var checking = false
    @State private var checked: String?
    @FocusState private var typing: Bool

    private var page: MacHelpPage { opened.last ?? .home }

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let wide = min(geo.size.width - 2 * macPageMargin(for: geo.size.width), Self.column)
            MacAccountScroll {
                VStack(alignment: .leading, spacing: 0) {
                    MacMenuLine(drawing: .shared("icon_back"), word: seen.say("common.back"), act: back)
                        .keyboardShortcut(.escape, modifiers: [])
                        .padding(.leading, -12)
                        .padding(.bottom, 16)
                        .accessibilityIdentifier("help.back")
                    MacPageName(words: reading?.title ?? seen.say("help.centre"))
                    if page == .home {
                        centre
                    } else if missing {
                        said("error.not_found")
                    } else if let reading {
                        let updated = macFormatDay(reading.updated, language: seen.language)
                        if !updated.isEmpty { intro(updated) }
                        article(reading.sections)
                        if !reading.related.isEmpty { links(reading.related).padding(.top, 32) }
                    } else {
                        said("say.loading")
                    }
                }
                .frame(width: wide, alignment: .leading)
                .frame(maxWidth: .infinity)
            }
            .id(page.path(language: ""))
        }
        .background(Back)
        .task(id: seen.language) {
            async let greeting = shell.read("/v1/hello", as: Hello.self)
            home = await shell.read(MacHelpPage.home.path(language: seen.language), as: HelpHome.self)
            off = home == nil
            hello = await greeting
        }
        .task(id: page.path(language: seen.language)) { await read(page) }
        .environment(\.openURL, OpenURLAction { url in
            guard url.scheme == Self.scheme else {
                return ["https", "mailto"].contains(url.scheme) ? .systemAction : .discarded
            }
            let key = url.lastPathComponent
            switch url.host {
            case "article": open(.article(key))
            case "legal": open(.policy(key))
            default: opened = []
            }
            return .handled
        })
    }

    // MARK: Moving between the pages

    private func open(_ next: MacHelpPage) {
        guard next != page else { return }
        reading = nil
        missing = false
        unfolded = []
        opened.append(next)
    }

    /// A page goes back to the one it was opened from, what was found goes back to the whole list, and
    /// the whole list goes back to where the viewer came from.
    private func back() {
        if !opened.isEmpty {
            reading = nil
            missing = false
            unfolded = []
            opened.removeLast()
        } else if found != nil {
            found = nil
            query = ""
        } else {
            shell.back()
        }
    }

    private func read(_ wanted: MacHelpPage) async {
        let path = wanted.path(language: seen.language)
        switch wanted {
        case .home, .results: return
        case .article:
            let answer = await shell.read(path, as: HelpArticle.self)
            guard !Task.isCancelled, page == wanted else { return }
            reading = answer.map { ($0.title, "", $0.sections, $0.related) }
        case .policy:
            let answer = await shell.read(path, as: HelpPolicy.self)
            guard !Task.isCancelled, page == wanted else { return }
            reading = answer.map { ($0.title, $0.updated, $0.sections, []) }
        }
        missing = reading == nil
    }

    private func look() {
        let words = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else {
            found = nil
            return
        }
        Task {
            if let answer = await shell.read(MacHelpPage.results(words).path(language: seen.language), as: HelpResults.self) {
                found = answer
            }
        }
    }

    // MARK: The first page

    @ViewBuilder private var centre: some SwiftUI.View {
        intro(seen.say("help.intro"))
        search.padding(.vertical, Self.between)
        if let found {
            if found.articles.isEmpty { said("error.not_found") } else { links(found.articles) }
        } else if off {
            said("help.off")
        } else if let home {
            if !home.popular.isEmpty { links(home.popular) }
            ForEach(home.topics, id: \.id) { topic in
                MacPartName(words: topic.title)
                ForEach(Array(topic.groups.enumerated()), id: \.element.id) { at, group in
                    VStack(alignment: .leading, spacing: 0) {
                        if !group.title.isEmpty {
                            Text(group.title)
                                .line(14, 500, high: 21)
                                .foregroundStyle(.white.opacity(MacAccount.soft))
                                .padding(.bottom, 12)
                                .accessibilityAddTraits(.isHeader)
                        }
                        links(group.articles)
                    }
                    .padding(.top, at > 0 ? Self.between : 0)
                }
            }
            if !home.policies.isEmpty {
                MacPartName(words: seen.say("help.policies"))
                MacCard {
                    ForEach(Array(home.policies.enumerated()), id: \.element.id) { at, policy in
                        MacAccountRow(name: policy.title) { open(.policy(policy.id)) }.parted(at > 0)
                    }
                }
            }
        } else {
            said("say.loading")
        }
        tools.padding(.top, 32)
    }

    private var search: some SwiftUI.View {
        HStack(spacing: 16) {
            MacDrawn(drawing: .shared("icon_search"))
            TextField("", text: $query, prompt: Text(seen.say("nav.search")).foregroundStyle(Muted))
                .textFieldStyle(.plain)
                .font(BrandFont.of(17))
                .foregroundStyle(.white)
                .tint(.white)
                .focused($typing)
                .onSubmit(look)
                .accessibilityLabel(seen.say("nav.search"))
            MacSmallButton(word: seen.say("nav.search"), act: look)
        }
        .padding(.leading, 16)
        .padding(.trailing, 10)
        .frame(height: 56)
        .contentShape(Rectangle())
        .onTapGesture { typing = true }
        .overlay {
            MacRounded(Corner.field)
                .strokeBorder(typing ? Color.white : MacAccount.line, lineWidth: typing ? 2 : 1)
                .allowsHitTesting(false)
        }
    }

    private var tools: some SwiftUI.View {
        let email = hello.map { $0.brand.supportEmail.trimmingCharacters(in: .whitespaces) } ?? ""
        return MacCard {
            MacAccountRow(drawing: .globe, name: seen.say("help.check"), help: checked ?? seen.say("help.check.hint"), act: check)
                .disabled(checking)
            MacRowWords(name: seen.say("help.contact")) {
                MacDrawn(drawing: .mail)
            } end: {
                EmptyView()
            } under: {
                MacRowHelp(words: email.isEmpty
                    ? Text(seen.say("help.contact.none"))
                    : Text(macFallbackWord(seen, "help.contact.hint", "") + " ") + Text(address(email)))
            }
            .parted()
        }
    }

    private func address(_ email: String) -> AttributedString {
        var words = AttributedString("\u{2068}\(email)\u{2069}")
        words.link = URL(string: "mailto:\(email)")
        words.underlineStyle = .single
        return words
    }

    private func links(_ all: [Contract.HelpLink]) -> some SwiftUI.View {
        MacCard {
            ForEach(Array(all.enumerated()), id: \.element.slug) { at, link in
                MacAccountRow(name: link.title, help: link.summary) { open(.article(link.slug)) }.parted(at > 0)
            }
        }
    }

    private func intro(_ words: String) -> some SwiftUI.View {
        Text(words)
            .line(16, high: 24)
            .foregroundStyle(.white.opacity(MacAccount.soft))
            .fixedSize(horizontal: false, vertical: true)
    }

    /// One quiet line where a list would be.
    private func said(_ key: String) -> some SwiftUI.View { intro(seen.say(key)).padding(.vertical, 8) }

    // MARK: An article

    /// The parts of a page one after the other. Folded ones that follow each other share a card.
    private func article(_ sections: [HelpSection]) -> some SwiftUI.View {
        ForEach(Self.runs(sections), id: \.first) { run in
            if sections[run[0]].folded {
                MacCard {
                    ForEach(run, id: \.self) { at in
                        let open = unfolded.contains(at)
                        MacAccountRow(name: sections[at].title, end: .fold(open)) { unfolded.formSymmetricDifference([at]) }
                            .parted(at != run[0])
                        if open {
                            text(sections[at], titled: false)
                                .padding(.horizontal, MacAccount.side)
                                .padding(.bottom, MacAccount.side)
                        }
                    }
                }
                .padding(.top, 32)
            } else {
                text(sections[run[0]], titled: true).padding(.top, Self.between)
            }
        }
    }

    /// The places of the parts, those that are folded together in one run.
    static func runs(_ sections: [HelpSection]) -> [[Int]] {
        sections.indices.reduce(into: []) { runs, at in
            if sections[at].folded, let last = runs.last?.last, sections[last].folded {
                runs[runs.count - 1].append(at)
            } else {
                runs.append([at])
            }
        }
    }

    private func text(_ section: HelpSection, titled: Bool) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 16) {
            if titled, !section.title.isEmpty {
                Text(section.title)
                    .line(20, 600, high: 28)
                    .foregroundStyle(.white)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 8)
                    .accessibilityAddTraits(.isHeader)
            }
            ForEach(Array(section.blocks.enumerated()), id: \.offset) { _, block in
                switch block.kind {
                case .heading:
                    ForEach(Array(block.lines.enumerated()), id: \.offset) { _, line in
                        written(line, 18, 600, high: 27, strength: 1).padding(.top, 8).accessibilityAddTraits(.isHeader)
                    }
                case .steps, .list:
                    VStack(alignment: .leading, spacing: 8) {
                        ForEach(Array(block.lines.enumerated()), id: \.offset) { at, line in
                            HStack(alignment: .top, spacing: 0) {
                                Text(block.kind == .steps ? number(at + 1) + "." : "•")
                                    .line(16, high: 26)
                                    .foregroundStyle(.white.opacity(0.85))
                                    .frame(width: 28, alignment: .leading)
                                written(line, 16, 400, high: 26)
                            }
                            .accessibilityElement(children: .combine)
                        }
                    }
                case .note:
                    VStack(alignment: .leading, spacing: 8) {
                        ForEach(Array(block.lines.enumerated()), id: \.offset) { _, line in written(line, 14, 400, high: 21) }
                    }
                    .padding(.horizontal, MacAccount.side)
                    .padding(.vertical, 16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .overlay(MacRounded(Corner.card).strokeBorder(MacAccount.line))
                default:
                    ForEach(Array(block.lines.enumerated()), id: \.offset) { _, line in written(line, 16, 400, high: 26) }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .textSelection(.enabled)
    }

    private static let scheme = "help-page"

    private func written(_ line: HelpLine, _ size: CGFloat, _ weight: Int, high: CGFloat, strength: CGFloat = 0.85) -> some SwiftUI.View {
        var words = AttributedString()
        for run in line.runs {
            var part = AttributedString(run.text)
            part.font = BrandFont.of(size, run.bold ? 600 : weight)
            part.foregroundColor = .white.opacity(run.bold ? 1 : strength)
            if let url = Self.leads(run.link) {
                part.link = url
                part.foregroundColor = .white
                part.underlineStyle = .single
            }
            words += part
        }
        return Text(words)
            .line(size, weight, high: high)
            .tint(.white)
            .fixedSize(horizontal: false, vertical: true)
    }

    /// Where a link in the help text leads: a page of Help, or out of the app.
    static func leads(_ link: String) -> URL? {
        if link == Address.help || link.hasPrefix(Address.help + "/") {
            let rest = link.dropFirst(Address.help.count).drop { $0 == "/" }
            return URL(string: "\(scheme)://" + (rest.contains("/") ? String(rest) : "centre"))
        }
        return link.hasPrefix("https://") || link.hasPrefix("mailto:") ? URL(string: link) : nil
    }

    private func check() {
        guard !checking else { return }
        checking = true
        checked = nil
        let started = Date()
        Task {
            let answered = await shell.read("/v1/hello") != nil
            let ms = max(1, Int(Date().timeIntervalSince(started) * 1000))
            checked = answered
                ? macFallbackWord(seen, "help.check.ok", "").fill("ms", ms)
                : macFallbackWord(seen, "help.check.fail", "")
            checking = false
        }
    }
}
