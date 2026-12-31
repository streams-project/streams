import Contract
import SurfacesShared
import SwiftUI

func factsOf(_ detail: TitleDetail, _ words: [String: String]) -> [String] {
    var out: [String] = []
    if let genre = detail.genres.first { out.append(genre) }
    if detail.hasYear { out.append(number(detail.year)) }
    if !detail.seasons.isEmpty {
        out.append(words.counted("title.season", detail.seasons.count))
    } else if detail.hasRuntimeMin, detail.runtimeMin > 0 {
        out.append(formatLength(words, Int(detail.runtimeMin)))
    }
    return out
}

/// The age mark with the word this language uses for it, in the colour the server gave.
func ageOf(_ detail: TitleDetail, _ words: [String: String]) -> AgeMark? {
    guard detail.hasAge, !detail.age.label.isEmpty else { return nil }
    var shown = detail.age
    shown.tone = toneOf(AgeInk.of(detail.age))
    shown.label = words["age.\(detail.age.label)"] ?? number(detail.age.label)
    return shown
}

private func toneOf(_ ink: AgeInk) -> AgeTone {
    switch ink {
    case .green: .green
    case .yellow: .yellow
    case .orange: .orange
    case .pink: .pink
    case .red: .red
    case .darkRed: .darkRed
    case .blue: .blue
    case .grey: .grey
    }
}

/// Genre, year, length and age in one line, and an empty line of the same height until they are read.
struct Facts: SwiftUI.View {
    let detail: TitleDetail?
    let words: [String: String]
    let page: Page

    init(_ detail: TitleDetail?, _ words: [String: String], page: Page) {
        self.detail = detail
        self.words = words
        self.page = page
    }

    var body: some SwiftUI.View {
        let said = detail.map { factsOf($0, words) } ?? []
        let size = max(page.of(24), 15)
        HStack(spacing: 0) {
            ForEach(Array(said.enumerated()), id: \.offset) { index, word in
                if index > 0 {
                    Circle().fill(Muted).frame(width: 4, height: 4).padding(.horizontal, 10).decoration()
                }
                Text(word).brand(size, 700).foregroundStyle(Ink).lineLimit(1).fixedSize()
            }
            if let detail, let age = ageOf(detail, words) {
                AgeTicket(age, size: max(page.of(20), 13)).padding(.leading, said.isEmpty ? 0 : 14)
            }
        }
        .frame(minHeight: BrandFont.drawn(max(page.of(20), 13)) * AgeTicket.high, alignment: .leading)
        .accessibilityElement(children: .combine)
        .accessibilityHidden(detail == nil)
    }
}
