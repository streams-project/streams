import Contract
import SurfacesShared
import SwiftUI

/// Who is in it and who made it, in the words the strings give, and nothing where nobody is named.
func credits(_ detail: TitleDetail, _ words: [String: String], rtl: Bool) -> [String] {
    let comma = rtl ? "\u{060C} " : ", "
    func line(_ key: String, _ names: [String]) -> String? {
        let shown = names.map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        guard let said = words[key], !said.isEmpty, !shown.isEmpty else { return nil }
        return said.fill("names", shown.joined(separator: comma))
    }
    return [
        line("title.starring", detail.cast),
        line(detail.isSeries ? "title.created_by" : "title.directed_by", detail.madeBy),
    ].compactMap { $0 }
}

/// When a title that is not out yet arrives, in the words the strings give.
func comingWords(_ detail: TitleDetail, _ words: [String: String]) -> String {
    guard detail.hasAvailableFrom, let pattern = words["gate.coming"], !pattern.isEmpty else { return "" }
    let day = comingDayWords(detail.availableFrom.rawValue)
    return day.isEmpty ? "" : pattern.fill("date", day)
}
