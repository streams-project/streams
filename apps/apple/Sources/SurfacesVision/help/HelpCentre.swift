import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftUI

private struct Reading: Equatable {
    let title: String
    let sections: [HelpSection]
}

/// The help centre: topics at the leading side, their articles beside them, and an article read
/// by scrolling it.
struct HelpCentre: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let page: Page
    let leave: () -> Void
    @State private var home: HelpHome?
    @State private var asked = false
    @State private var topic = 0
    @State private var open: String?
    @State private var reading: Reading?

    private var query: String { seen.language.isEmpty ? "" : "?lang=\(seen.language)" }

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 24) {
            if open != nil {
                PageHead(title: reading?.title ?? "", backWord: seen.say("common.back"), page: page) { open = nil; reading = nil }
                article
            } else {
                PageHead(title: seen.say("help.centre"), help: seen.say("help.intro"), backWord: seen.say("common.back"), page: page, back: leave)
                if let home { list(home) } else if asked {
                    Text(seen.say("help.off")).brand(page.of(32)).foregroundStyle(Muted).frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
        }
        .task(id: seen.language) {
            home = await shell.read("/v1/help" + query).flatMap { try? HelpHome(serializedBytes: $0) }
            asked = true
        }
        .task(id: open) { await read() }
    }

    private func list(_ home: HelpHome) -> some SwiftUI.View {
        Columns(page: page) {
            ForEach(Array(home.topics.enumerated()), id: \.offset) { index, one in
                PickLine(word: one.title, chosen: index == topic, chosenWord: seen.say("say.chosen"), page: page) { topic = index }
            }
            PickLine(word: seen.say("help.policies"), chosen: topic == home.topics.count, chosenWord: seen.say("say.chosen"), page: page) {
                topic = home.topics.count
            }
        } shown: {
            if topic < home.topics.count {
                ForEach(home.topics[topic].groups, id: \.id) { group in
                    Text(group.title).brand(page.of(30), 700).foregroundStyle(Muted).padding(.top, 12).accessibilityAddTraits(.isHeader)
                    ForEach(group.articles, id: \.slug) { one in
                        ListRow(label: one.title, page: page) { open = "/v1/help/articles/" + one.slug }
                    }
                }
            } else {
                ForEach(home.policies, id: \.id) { one in
                    ListRow(label: one.title, page: page) { open = "/v1/help/policies/" + one.id }
                }
            }
        }
    }

    @ViewBuilder
    private var article: some SwiftUI.View {
        if let reading {
            ScrollView {
                HelpBody(sections: reading.sections, page: page)
                    .frame(maxWidth: 860, alignment: .leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, page.edge)
                    .padding(.bottom, page.edge)
            }
        } else {
            ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func read() async {
        guard let open else { return }
        let answer = await shell.read(open + query)
        guard self.open == open else { return }
        if open.contains("/policies/"), let got = answer.flatMap({ try? HelpPolicy(serializedBytes: $0) }) {
            reading = Reading(title: got.title, sections: got.sections)
        } else if let got = answer.flatMap({ try? HelpArticle(serializedBytes: $0) }) {
            reading = Reading(title: got.title, sections: got.sections)
        } else {
            reading = Reading(title: seen.say("help.off"), sections: [])
        }
    }
}

private func marked(_ line: HelpLine, _ size: CGFloat, _ weight: Int = 400) -> AttributedString {
    line.runs.reduce(into: AttributedString()) { out, run in
        var part = AttributedString(run.text)
        part.font = BrandFont.of(size, run.bold ? 700 : weight)
        out += part
    }
}

/// The sections of an article or a policy.
struct HelpBody: SwiftUI.View {
    let sections: [HelpSection]
    let page: Page

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 20) {
            ForEach(Array(sections.enumerated()), id: \.offset) { _, section in
                if section.hasTitle { Text(section.title).brand(page.of(36), 700).foregroundStyle(Ink).accessibilityAddTraits(.isHeader) }
                ForEach(Array(section.blocks.enumerated()), id: \.offset) { _, one in block(one) }
            }
        }
    }

    @ViewBuilder
    private func block(_ one: HelpBlock) -> some SwiftUI.View {
        switch one.kind {
        case .heading:
            if let first = one.lines.first { Text(marked(first, page.of(36), 700)).foregroundStyle(Ink).accessibilityAddTraits(.isHeader) }
        case .steps: list(one.lines) { number($0 + 1) + "." }
        case .list: list(one.lines) { _ in "•" }
        case .note:
            if let first = one.lines.first { words(first).padding(18).background(Quiet, in: shapeOf(Round.field)) }
        case .paragraph:
            if let first = one.lines.first { words(first) }
        default: EmptyView()
        }
    }

    private func words(_ line: HelpLine) -> some SwiftUI.View {
        Text(marked(line, page.of(30))).lines(page.of(30), page.of(44)).foregroundStyle(InkSoft)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func list(_ lines: [HelpLine], _ mark: @escaping (Int) -> String) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(Array(lines.enumerated()), id: \.offset) { index, line in
                HStack(alignment: .firstTextBaseline, spacing: 0) {
                    Text(mark(index)).brand(page.of(30), 700).foregroundStyle(Ink).frame(width: 34, alignment: .leading)
                    words(line)
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
