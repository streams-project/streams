import Contract
import Ports
import SurfacesShared
import SwiftUI

/// Something of the service's to read through: an answer, or a policy.
struct Reading: View {
    let shell: Shell
    let seen: Seen
    let title: String
    let address: String
    var open: (HelpLink) -> Void = { _ in }
    let back: () -> Void

    @State private var sections: [HelpSection]?
    @State private var related: [HelpLink] = []
    @State private var refused = false
    @State private var unfolded: Set<Int> = []

    var body: some View {
        let words = seen.words
        StepPage(title: title, backSays: words["common.back"] ?? "", back: back) {
            if refused {
                Problem(title: words["error.no_server"] ?? "", action: words["say.try_again"] ?? "") { Task { await read() } }.padding(.vertical, 60)
            } else {
                VStack(alignment: .leading, spacing: 20) {
                    if sections == nil {
                        ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 160).accessibilityLabel(words["say.loading"] ?? "")
                    }
                    ForEach(Array((sections ?? []).enumerated()), id: \.offset) { at, section in part(at, section) }
                    if !related.isEmpty {
                        VStack(spacing: 1) {
                            ForEach(related, id: \.slug) { link in
                                OpenLine(mark: .page, name: link.title, help: link.summary) { open(link) }.padding(.bottom, 7)
                            }
                        }
                        .padding(.top, 12)
                    }
                }
                .padding(16)
            }
        }
        .task(id: address) { await read() }
    }

    @ViewBuilder
    private func part(_ at: Int, _ section: HelpSection) -> some View {
        let shut = section.folded && !unfolded.contains(at)
        VStack(alignment: .leading, spacing: 12) {
            if !section.title.isEmpty {
                if section.folded {
                    Button { withAnimation(.easeOut(duration: 0.2)) { _ = shut ? unfolded.insert(at).inserted : unfolded.remove(at) != nil } } label: {
                        HStack {
                            Text(section.title).brand(18, 700).foregroundStyle(.white).multilineTextAlignment(.leading)
                            Spacer(minLength: 12)
                            Icon("icon_caret_down", 14).rotationEffect(.degrees(shut ? 0 : 180))
                        }
                        .frame(minHeight: 44)
                    }
                    .buttonStyle(Pressed())
                    .saysItsWords(on: !shut)
                } else {
                    Text(section.title).brand(18, 700).foregroundStyle(.white).accessibilityAddTraits(.isHeader)
                }
            }
            if !shut {
                ForEach(Array(section.blocks.enumerated()), id: \.offset) { _, block in BlockView(block: block) }
            }
        }
    }

    private func read() async {
        refused = false
        let path = address + inLanguage(seen.language)
        if address.contains("/articles/") {
            let found = await shell.read(path, as: HelpArticle.self)
            sections = found?.sections
            related = found?.related ?? []
        } else {
            sections = await shell.read(path, as: HelpPolicy.self)?.sections
        }
        refused = sections == nil
    }
}

/// One block of something to read: a paragraph, a heading, steps, a list or a note.
private struct BlockView: View {
    let block: HelpBlock

    var body: some View {
        switch block.kind {
        case .heading:
            ForEach(Array(block.lines.enumerated()), id: \.offset) { _, line in
                words(line, 16, 700).accessibilityAddTraits(.isHeader)
            }
        case .steps, .list:
            VStack(alignment: .leading, spacing: 10) {
                ForEach(Array(block.lines.enumerated()), id: \.offset) { at, line in
                    HStack(alignment: .firstTextBaseline, spacing: 12) {
                        Text(block.kind == .steps ? number(at + 1) : "•").brand(16, 700).foregroundStyle(.white).frame(minWidth: 18, alignment: .leading)
                        words(line, 16, 400)
                    }
                    .accessibilityElement(children: .combine)
                }
            }
        case .note:
            VStack(alignment: .leading, spacing: 8) {
                ForEach(Array(block.lines.enumerated()), id: \.offset) { _, line in words(line, 15, 400) }
            }
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.card))
        case .tool:
            // What a tool does stands in the app's own pages. One this app has not got is left out,
            // as the contract asks.
            EmptyView()
        default:
            ForEach(Array(block.lines.enumerated()), id: \.offset) { _, line in words(line, 16, 400) }
        }
    }

    private func words(_ line: HelpLine, _ size: CGFloat, _ weight: Int) -> some View {
        var whole = AttributedString()
        for run in line.runs {
            var piece = AttributedString(run.text)
            piece.font = BrandFont.of(size, run.bold ? 700 : weight)
            // Only an address on the web is a way out of the app. One inside the help is words.
            if run.hasLink, let to = URL(string: run.link), to.scheme == "https" || to.scheme == "mailto" {
                piece.link = to
                piece.underlineStyle = .single
            }
            whole.append(piece)
        }
        return Text(whole)
            .foregroundStyle(weight >= 700 ? .white : Color.white.opacity(0.88))
            .tint(.white)
            .lineSpacing(5)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}
