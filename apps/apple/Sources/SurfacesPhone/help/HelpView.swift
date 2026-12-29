import Contract
import Ports
import SurfacesShared
import SwiftUI

/// Help: what is read most, every topic with its answers, a search over them, and the ways to a
/// person (reference: note 08 §4, a title over a list of rows and "Contact us" under them. Their
/// answers open on a website; ours are the service's own and open here).
struct HelpView: View {
    let shell: Shell
    let seen: Seen

    @Environment(Place.self) private var place: Place?
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var home: HelpHome?
    @State private var refused = false
    @State private var mail = ""
    @State private var asked = ""
    @State private var found: [HelpLink]?
    /// The pages opened one over another from this one.
    @State private var reading: [Open] = []

    private enum Open: Hashable {
        case article(String, String), policy(String, String), network
    }

    var body: some View {
        let words = seen.words
        ZStack {
            StepPage(title: words["help.title"] ?? "", backSays: words["common.back"] ?? "", back: { shell.back() }) {
                VStack(alignment: .leading, spacing: 1) {
                    Text(words["help.intro"] ?? "").brand(15, 400).foregroundStyle(quietInk).padding(.horizontal, 16).padding(.vertical, 10)
                    if home != nil { box(words) }
                    if let found, !asked.isEmpty {
                        ForEach(found, id: \.slug) { answer($0) }
                        if found.isEmpty { Text(words["error.not_found"] ?? "").brand(16, 400).foregroundStyle(quietInk).padding(16) }
                    } else {
                        topics(words)
                    }
                }
            }
            .unread(!reading.isEmpty)
            ForEach(Array(reading.enumerated()), id: \.offset) { at, open in
                page(open)
                    .id(open)
                    .unread(at < reading.count - 1)
                    .transition(comes(from: .trailing, still))
                    .zIndex(Double(at + 1))
            }
        }
        .task { await read() }
        .task(id: asked) { await search() }
    }

    @ViewBuilder
    private func topics(_ words: [String: String]) -> some View {
        if refused { Text(words["help.off"] ?? "").brand(16, 400).foregroundStyle(quietInk).padding(16) }
        ForEach(home?.topics ?? [], id: \.id) { topic in
            GroupName(word: topic.title)
            ForEach(topic.groups, id: \.id) { group in
                ForEach(group.articles, id: \.slug) { answer($0) }
            }
        }
        if let policies = home?.policies, !policies.isEmpty {
            GroupName(word: words["help.policies"] ?? "")
            ForEach(policies, id: \.id) { policy in
                OpenLine(mark: .page, name: policy.title, stand: .flat) { push(.policy(policy.id, policy.title)) }
            }
        }
        GroupName(word: words["help.network"] ?? "")
        OpenLine(mark: .antenna, name: words["help.check"] ?? "", stand: .flat) { push(.network) }

        GroupName(word: words["help.contact"] ?? "")
        if let to = URL(string: "mailto:\(mail)"), !mail.isEmpty {
            Link(destination: to) {
                SetLine(
                    mark: .icon("icon_question"), name: mail,
                    help: (words["help.contact.hint"] ?? "").fill("brand", seen.brand), stand: .flat
                ) { Onward() }
            }
            .buttonStyle(Pressed())
            .saysItsWords()
        } else {
            Text(words["help.contact.none"] ?? "").brand(15, 400).foregroundStyle(quietInk).padding(.horizontal, 16)
        }
    }

    private func box(_ words: [String: String]) -> some View {
        HStack(spacing: 12) {
            Icon("icon_search", 20, tint: quietInk).decoration()
            ZStack(alignment: .leading) {
                if asked.isEmpty {
                    Text(words["nav.search"] ?? "")
                        .font(BrandFont.of(16, 400))
                        .foregroundStyle(quietInk)
                        .lineLimit(1)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
                TextField("", text: $asked)
                    .font(BrandFont.of(16, 400))
                    .multilineTextAlignment(.leading)
                    .foregroundStyle(.white)
                    .tint(.white)
                    .submitLabel(.search)
                    .autocorrectionDisabled()
                    .accessibilityLabel(words["nav.search"] ?? "")
            }
            if !asked.isEmpty { RoundClose(says: words["say.close"] ?? "", size: 22) { asked = "" } }
        }
        .padding(.horizontal, 14)
        .frame(minHeight: 48)
        .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
        .padding(.horizontal, 16)
        .padding(.bottom, 12)
    }

    private func answer(_ link: HelpLink) -> some View {
        OpenLine(mark: .page, name: link.title, help: link.summary, stand: .flat) { push(.article(link.slug, link.title)) }
    }

    @ViewBuilder
    private func page(_ open: Open) -> some View {
        switch open {
        case .article(let slug, let title):
            Reading(shell: shell, seen: seen, title: title, address: "/v1/help/articles/\(inAddress(slug))", open: { push(.article($0.slug, $0.title)) }, back: pop)
        case .policy(let id, let title):
            Reading(shell: shell, seen: seen, title: title, address: "/v1/help/policies/\(inAddress(id))", back: pop)
        case .network: CheckNetwork(shell: shell, seen: seen, back: pop)
        }
    }

    private func push(_ open: Open) { withAnimation(.easeOut(duration: 0.25)) { reading.append(open) } }
    private func pop() { withAnimation(.easeOut(duration: 0.22)) { _ = reading.popLast() } }

    private func read() async {
        async let hello = shell.read("/v1/hello", as: Hello.self)
        home = await shell.read("/v1/help" + inLanguage(seen.language), as: HelpHome.self)
        refused = home == nil
        mail = await hello?.brand.supportEmail ?? ""
    }

    private func search() async {
        let typed = asked.trimmingCharacters(in: .whitespaces)
        guard !typed.isEmpty else { return found = nil }
        // Not on every letter: the last one typed is the one meant.
        try? await Task.sleep(for: .milliseconds(250))
        guard !Task.isCancelled else { return }
        let language = seen.language.isEmpty ? "" : "&lang=\(seen.language)"
        let answer = await shell.read("/v1/help/search?q=\(inAddress(typed))\(language)", as: HelpResults.self)
        guard !Task.isCancelled else { return }
        found = answer?.articles ?? []
    }
}
