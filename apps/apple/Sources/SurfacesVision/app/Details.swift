import Contract
import Ports
import SwiftUI

/// The details read so far, so a title seen twice is asked for once.
@MainActor
public final class DetailStore {
    var kept: [TitleKey: TitleDetail] = [:]
    public init() {}
}

@MainActor
func detailOf(_ shell: Shell, _ store: DetailStore, _ title: TitleKey) async -> TitleDetail? {
    if let kept = store.kept[title] { return kept }
    guard let body = await shell.read("/v1/titles/" + title.rawValue.replacingOccurrences(of: ":", with: "/")),
          let detail = try? TitleDetail(serializedBytes: body) else { return nil }
    store.kept[title] = detail
    return detail
}

extension TitleDetail {
    var isSeries: Bool { title.rawValue.hasPrefix("tv:") }
    var path: String { title.rawValue.replacingOccurrences(of: ":", with: "/") }
}
