import Contract
import SwiftUI

private func formatLength(_ words: [String: String], _ minutes: Int) -> String {
    let h = minutes / 60
    let m = minutes % 60
    if h > 0 && m > 0 {
        let hText = words.counted("title.length.hours", h)
        let mText = words.counted("title.length.minutes", m)
        let pattern = words["title.length.both"] ?? "{hours} {minutes}"
        return pattern.replacingOccurrences(of: "{hours}", with: hText).replacingOccurrences(of: "{minutes}", with: mText)
    } else if h > 0 {
        return words.counted("title.length.hours", h)
    } else {
        return words.counted("title.length.minutes", m)
    }
}

private func facts(_ detail: TitleDetail, _ words: [String: String]) -> [String] {
    var out: [String] = []
    if let genre = detail.genres.first { out.append(genre) }
    if let year = detail.hasYear ? detail.year : nil { out.append(number(year)) }
    let seasons = detail.seasons.count ?? 0
    if seasons > 0 {
        out.append(words.counted("title.season", seasons))
    } else if let minutes = detail.hasRuntimeMin ? detail.runtimeMin : nil, minutes > 0 {
        out.append(formatLength(words, Int(minutes)))
    }
    return out
}

/// The age mark as it is drawn: the label in the viewer's language and digits, and the colours read
/// off the mark as sent, so a translated label never changes its colour (Facts.kt `ageOf`).
func shownAge(_ detail: TitleDetail, _ words: [String: String]) -> AgeMark? {
    detail.hasAge ? shownAge(detail.age, words) : nil
}

func shownAge(_ sent: AgeMark, _ words: [String: String]) -> AgeMark {
    var shown = sent
    shown.tone = tone(AgeInk.of(sent))
    shown.label = words["age.\(sent.label)"] ?? number(sent.label)
    return shown
}

private func tone(_ ink: AgeInk) -> AgeTone {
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

/// The age ticket's type size and the room before it, in reference pixels (AgeLabel.java TYPE, BEFORE).
let ageType: CGFloat = 20
let ageBefore: CGFloat = 20

/// The line of facts about a title, in one order on every screen: genre, year, length, age. The age
/// is a ticket and not a word, so it stands apart by its shape and takes no dot, as on Android TV.
public struct Facts: View {
    public let detail: TitleDetail
    public let words: [String: String]

    public init(_ detail: TitleDetail, _ words: [String: String]) {
        self.detail = detail
        self.words = words
    }

    public var body: some View {
        HStack(spacing: 0) {
            ForEach(Array(facts(detail, words).enumerated()), id: \.offset) { index, word in
                if index > 0 {
                    Circle().fill(Muted).frame(width: 6.ref, height: 6.ref).padding(.horizontal, 14.ref)
                }
                Text(word).brand(24, 700).foregroundStyle(.white).lineLimit(1).fixedSize()
            }
            if let age = shownAge(detail, words) {
                AgeTicket(age, size: ageType).padding(.leading, facts(detail, words).isEmpty ? 0 : ageBefore.ref)
            }
        }
    }
}
