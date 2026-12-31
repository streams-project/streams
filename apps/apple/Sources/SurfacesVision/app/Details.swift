import Contract
import Ports
import SwiftUI

/// The details read so far, so a title seen twice is asked for once.
@MainActor
public final class DetailStore {
    var kept: [TitleKey: TitleDetail] = [:]
    /// Reads under way, so that a page drawn twice while it opens asks the server once.
    var asking: [TitleKey: Task<TitleDetail?, Never>] = [:]
    public init() {}
}

@MainActor
func detailOf(_ shell: Shell, _ store: DetailStore, _ title: TitleKey) async -> TitleDetail? {
    if let kept = store.kept[title] { return kept }
    let asking = store.asking[title] ?? Task { @MainActor in
        await shell.read("/v1/titles/" + title.rawValue.replacingOccurrences(of: ":", with: "/"))
            .flatMap { try? TitleDetail(serializedBytes: $0) }
    }
    store.asking[title] = asking
    let detail = await asking.value
    store.asking[title] = nil
    if let detail { store.kept[title] = detail }
    return detail
}

extension TitleDetail {
    var isSeries: Bool { title.rawValue.hasPrefix("tv:") }
    var path: String { title.rawValue.replacingOccurrences(of: ":", with: "/") }
}
