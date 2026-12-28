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

private enum HelpContent {
    case home(HelpHome), results(HelpResults), reading(String, [HelpSection], [Contract.HelpLink])
    case loading, failed
}

struct MacHelpView: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @State private var query = ""
    @State private var history: [MacHelpPage] = []
    @State private var content = HelpContent.loading
    @State private var retry = 0
    @State private var checking = false
    @State private var result: String?

    private var page: MacHelpPage {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return history.last ?? (term.isEmpty ? .home : .results(term))
    }

    var body: some SwiftUI.View {
        let request = page.path(language: seen.language)
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                if history.isEmpty {
                    header
                } else {
                    Button { history.removeLast() } label: {
                        Label(seen.say("help.back"), systemImage: "chevron.backward")
                            .font(BrandFont.of(14, 600))
                    }
                    .buttonStyle(.plain)
                    .keyboardShortcut(.escape, modifiers: [])
                }

                switch content {
                case .home(let home):
                    catalogue(home)
                case .results(let matches):
                    if matches.articles.isEmpty {
                        Text(seen.say("error.not_found")).foregroundStyle(Muted)
                    } else {
                        panel { articles(matches.articles, summaries: true) }
                    }
                case .reading(let title, let sections, let related):
                    Text(title).font(BrandFont.of(30, 800)).accessibilityAddTraits(.isHeader)
                    reading(sections)
                    if !related.isEmpty { panel { articles(related) } }
                case .loading:
                    ProgressView().frame(maxWidth: .infinity)
                case .failed:
                    Button(seen.say("problem.retry")) { retry += 1 }
                }

                HStack(spacing: 14) {
                    Image(systemName: "wifi")
                    Text(result ?? seen.say("help.network")).font(BrandFont.of(14, 500))
                    Spacer()
                    if checking { ProgressView().controlSize(.small) }
                    Button(seen.say("help.check"), action: runCheck)
                        .buttonStyle(.plain)
                        .font(BrandFont.of(14, 700))
                        .padding(.horizontal, 18)
                        .frame(height: 38)
                        .macGlass(Corner.button)
                        .disabled(checking)
                }
                .padding(.vertical, 10)
            }
            .foregroundStyle(.white)
            .padding(.horizontal, 32)
            .padding(.vertical, 24)
            .frame(maxWidth: history.isEmpty ? 1040 : 800, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .id(history.last?.path(language: seen.language))
        .task(id: "\(request)#\(retry)") {
            let destination = page
            content = .loading
            let next: HelpContent?
            switch destination {
            case .home:
                next = await shell.read(request, as: HelpHome.self).map(HelpContent.home)
            case .results:
                do { try await Task.sleep(for: .milliseconds(220)) } catch { return }
                next = await shell.read(request, as: HelpResults.self).map(HelpContent.results)
            case .article:
                next = await shell.read(request, as: HelpArticle.self).map { .reading($0.title, $0.sections, $0.related) }
            case .policy:
                next = await shell.read(request, as: HelpPolicy.self).map { .reading($0.title, $0.sections, []) }
            }
            guard !Task.isCancelled, page == destination else { return }
            content = next ?? .failed
        }
    }

    private var header: some SwiftUI.View {
        VStack(spacing: 14) {
            Text(seen.say("help.centre")).font(BrandFont.of(34, 800)).accessibilityAddTraits(.isHeader)
            Text(seen.say("help.intro")).font(BrandFont.of(15, 400)).foregroundStyle(Muted)
            HStack(spacing: 12) {
                Icon("icon_search", 18, tint: Muted)
                TextField(seen.say("nav.search"), text: $query).textFieldStyle(.plain).font(BrandFont.of(16, 500))
                if !query.isEmpty {
                    Button { query = "" } label: { Image(systemName: "xmark.circle.fill") }
                        .buttonStyle(.plain).says(seen.say("common.cancel"))
                }
            }
            .padding(.horizontal, 18)
            .frame(maxWidth: 600, minHeight: 46)
            .macGlass(Corner.button)
        }
        .frame(maxWidth: .infinity)
    }

    private func panel<C: SwiftUI.View>(@ViewBuilder _ children: () -> C) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 12) { children() }
            .padding(20)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color(white: 0.105), in: MacRounded(Corner.panel))
            .macRim(Corner.panel)
    }

    private func catalogue(_ home: HelpHome) -> some SwiftUI.View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 18, alignment: .top), count: 2), spacing: 18) {
            if !home.popular.isEmpty {
                panel {
                    Text(seen.say("help.title")).font(BrandFont.of(18, 700)).accessibilityAddTraits(.isHeader)
                    articles(home.popular)
                }
            }
            ForEach(home.topics, id: \.id) { topic in
                panel {
                    Text(topic.title).font(BrandFont.of(18, 700)).accessibilityAddTraits(.isHeader)
                    ForEach(topic.groups, id: \.id) { group in
                        DisclosureGroup {
                            articles(group.articles)
                        } label: {
                            Text(group.title).font(BrandFont.of(15, 500))
                        }
                        .disclosureGroupStyle(HelpDisclosureStyle())
                    }
                }
            }
            if !home.policies.isEmpty {
                panel {
                    Text(seen.say("help.policies")).font(BrandFont.of(18, 700)).accessibilityAddTraits(.isHeader)
                    ForEach(home.policies, id: \.id) { policy in
                        row(policy.title, "", .policy(policy.id))
                    }
                }
            }
        }
    }

    private func articles(_ links: [Contract.HelpLink], summaries: Bool = false) -> some SwiftUI.View {
        ForEach(links, id: \.slug) { link in
            row(link.title, summaries ? link.summary : "", .article(link.slug))
        }
    }

    private func row(_ title: String, _ summary: String, _ destination: MacHelpPage) -> some SwiftUI.View {
        Button { history.append(destination) } label: {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text(title).font(BrandFont.of(14, 500))
                    if !summary.isEmpty { Text(summary).font(BrandFont.of(13, 400)).foregroundStyle(Muted) }
                }
                Spacer()
                Image(systemName: "chevron.forward").font(.caption).foregroundStyle(Muted)
            }
            .padding(.vertical, 3)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .says(title)
    }

    private func reading(_ sections: [HelpSection]) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 16) {
            ForEach(Array(sections.enumerated()), id: \.offset) { _, section in
                if section.hasTitle { Text(section.title).font(BrandFont.of(20, 700)).accessibilityAddTraits(.isHeader) }
                ForEach(Array(section.blocks.enumerated()), id: \.offset) { _, block in
                    ForEach(Array(block.lines.enumerated()), id: \.offset) { index, line in
                        HStack(alignment: .firstTextBaseline) {
                            if block.kind == .steps { Text(number(index + 1) + ".") }
                            if block.kind == .list { Text("•") }
                            Text(marked(line, heading: block.kind == .heading)).lineSpacing(4)
                        }
                    }
                }
            }
        }
        .textSelection(.enabled)
        .environment(\.openURL, OpenURLAction { url in
            if url.scheme == "streams-help" {
                let key = url.lastPathComponent
                history.append(url.host == "legal" ? .policy(key) : .article(key))
                return .handled
            }
            return ["https", "mailto"].contains(url.scheme) ? .systemAction : .discarded
        })
    }

    private func marked(_ line: HelpLine, heading: Bool) -> AttributedString {
        var text = AttributedString()
        for run in line.runs {
            var part = AttributedString(run.text)
            part.font = BrandFont.of(heading ? 18 : 16, heading || run.bold ? 700 : 400)
            if run.link.hasPrefix(Address.help + "/article/") || run.link.hasPrefix(Address.help + "/legal/") {
                part.link = URL(string: "streams-help://" + run.link.dropFirst(Address.help.count + 1))
            } else if run.link.hasPrefix("https://") || run.link.hasPrefix("mailto:") {
                part.link = URL(string: run.link)
            }
            text += part
        }
        return text
    }

    private func runCheck() {
        checking = true
        result = nil
        let started = Date()
        Task {
            let reply = await shell.read("/v1/ready")
            let ms = max(1, Int(Date().timeIntervalSince(started) * 1000))
            if reply != nil {
                result = macFallbackWord(seen, "help.check.ok", "{brand} answered in {ms} ms.")
                    .fill("brand", seen.brand)
                    .fill("ms", ms)
            } else {
                result = macFallbackWord(seen, "help.check.fail", "{brand} did not answer.")
                    .fill("brand", seen.brand)
            }
            checking = false
        }
    }
}

private struct HelpDisclosureStyle: DisclosureGroupStyle {
    func makeBody(configuration: Configuration) -> some SwiftUI.View {
        Button {
            configuration.isExpanded.toggle()
        } label: {
            HStack {
                configuration.label
                Spacer()
                Image(systemName: configuration.isExpanded ? "chevron.down" : "chevron.forward")
                    .font(.caption).foregroundStyle(Muted)
                    .accessibilityHidden(true)
            }
            .padding(.vertical, 3)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityRepresentation {
            DisclosureGroup(isExpanded: configuration.$isExpanded) {
                EmptyView()
            } label: {
                configuration.label
            }
            .disclosureGroupStyle(.automatic)
        }
        if configuration.isExpanded {
            configuration.content.padding(.leading, 14)
        }
    }
}
