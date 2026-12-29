import Contract
import SwiftUI

/// The lines under a title's story that name who is in it and who made it, as the reference's title
/// page carries them under the synopsis. The same rule as Credits.kt: `title.starring`, then
/// `title.created_by` for a series or `title.directed_by` for a film; a list the server leaves empty,
/// or a run without the words, draws no line. Names are joined with a comma, the Arabic comma in a
/// right to left language.
func credits(_ detail: TitleDetail, _ words: [String: String], rtl: Bool) -> [String] {
    let comma = rtl ? "\u{060C} " : ", "
    var out: [String] = []
    func line(_ key: String, _ names: [String]) {
        let said = words[key] ?? ""
        let shown = names.map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        if !said.isEmpty, !shown.isEmpty { out.append(said.fill("names", shown.joined(separator: comma))) }
    }
    line("title.starring", detail.cast)
    line(detail.title.kind == .tv ? "title.created_by" : "title.directed_by", detail.madeBy)
    return out
}

/// The cast and makers lines: the gap above them, their type and line height (TitlePage.kt).
let creditsGap: CGFloat = 10
let creditsType: CGFloat = 22
let creditsLine: CGFloat = 30
