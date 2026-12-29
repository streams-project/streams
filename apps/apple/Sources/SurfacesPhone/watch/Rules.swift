import Contract
import Ports
import SurfacesShared
import SwiftUI

let phoneSeekStepMs: Int64 = 10_000

func phoneClock(_ ms: Int64) -> String {
    let seconds = max(0, ms / 1000)
    if seconds >= 3600 {
        return number(String(format: "%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60))
    }
    return number(String(format: "%d:%02d", seconds / 60 % 60, seconds % 60))
}

func seekBackTarget(_ positionMs: Int64) -> Int {
    Int(max(0, positionMs - phoneSeekStepMs))
}

func seekForwardTarget(_ positionMs: Int64, lengthMs: Int64) -> Int {
    let raw = positionMs + phoneSeekStepMs
    return lengthMs > 0 ? Int(min(raw, lengthMs)) : Int(max(0, raw))
}

/// The address that plays an episode.
func watchAddress(_ title: TitleKey, _ season: UInt32, _ episode: UInt32) -> String {
    "\(Address.watch)\(title.rawValue.replacingOccurrences(of: ":", with: "/"))/\(season)/\(episode)"
}

enum PhoneSkipTarget: Equatable {
    case seek(Int)
    case next(String)
}

struct PhoneSkipOffer: Equatable {
    let labelKey: String
    let target: PhoneSkipTarget
}

func activeWindow(in windows: [TimeWindow]?, at positionMs: Int64, kinds: Set<WindowKind>) -> TimeWindow? {
    windows?.first { kinds.contains($0.kind) && positionMs >= Int64($0.startMs) && positionMs < Int64($0.endMs) }
}

func activeSkipOffer(play: PlayView?, positionMs: Int64) -> PhoneSkipOffer? {
    guard let play, play.state != .failed, play.stillAsking != true else { return nil }
    if let part = activeWindow(in: play.windows, at: positionMs, kinds: [.intro, .recap]) {
        let key = part.kind == .intro ? "player.skip_intro" : "player.skip_recap"
        return PhoneSkipOffer(labelKey: key, target: .seek(Int(part.hasSeekToMs ? part.seekToMs : part.endMs)))
    }
    guard let episode = play.hasNextEpisode ? play.nextEpisode : nil,
          activeWindow(in: play.windows, at: positionMs, kinds: [.credits]) != nil else {
        return nil
    }
    return PhoneSkipOffer(labelKey: "player.next", target: .next(watchAddress(play.title, episode.season, episode.episode)))
}

func uniqueTracks(_ tracks: [Track]) -> [Track] {
    var order: [String] = []
    var groups: [String: [Track]] = [:]
    for track in tracks {
        let key = track.hasLang ? track.lang : track.id
        if groups[key] == nil { order.append(key) }
        groups[key, default: []].append(track)
    }
    return order.compactMap { key in
        groups[key].flatMap { same in same.first { $0.selected == true } ?? same.first }
    }
}

func phoneTrackName(_ track: Track, _ language: String) -> String {
    let locale = language.isEmpty ? "en" : language
    if let lang = track.hasLang ? track.lang : nil,
       let word = Locale(identifier: locale).localizedString(forLanguageCode: lang),
       !word.isEmpty {
        return word.prefix(1).uppercased() + word.dropFirst()
    }
    if let label = track.hasLabel ? track.label : nil, !label.isEmpty { return label }
    return track.id
}

@MainActor
func positionWords(_ seen: Seen, at ms: Int64) -> String {
    seen.lengthMs > 0
        ? seen.say("say.position")
            .fill("at", phoneClock(ms))
            .fill("length", phoneClock(seen.lengthMs))
        : phoneClock(ms)
}
