import Contract
import Foundation
import Ports
import SurfacesShared

/// One thing the strip under the bar offers: a sound with or without words, or a way to more.
struct Choice: Equatable {
    enum Leads: Equatable { case here, panel, nextFile }
    let word: String
    var audio: Track?
    var text: Track?
    var ticked = false
    var leads = Leads.here
}

@MainActor
func isLive(_ seen: Seen) -> Bool {
    switch seen.play?.state {
    case nil, .resolving, .starting, .failed: false
    default: seen.lengthMs <= 0
    }
}

func seekAim(from: Int64, by: Int64, length: Int64) -> Int64 {
    min(max(from + by, 0), length > 0 ? length : .max)
}

func nameOf(_ track: Track, _ language: String) -> String {
    if track.hasLang, let word = Locale(identifier: language).localizedString(forLanguageCode: track.lang), !word.isEmpty {
        return word.prefix(1).uppercased() + word.dropFirst()
    }
    return track.hasLabel && !track.label.isEmpty ? track.label : track.id
}

/// One track for each language: the one playing, or the first.
func oneOfEach(_ tracks: [Track]) -> [Track] {
    var order: [String] = [], groups: [String: [Track]] = [:]
    for track in tracks {
        let key = track.hasLang ? track.lang : track.id
        if groups[key] == nil { order.append(key) }
        groups[key, default: []].append(track)
    }
    return order.compactMap { key in groups[key].flatMap { same in same.first(where: \.selected) ?? same.first } }
}

func sidecarTracks(_ play: PlayView?) -> [Track] {
    let active = activeSidecarFileId(for: play)
    return sidecarLanguages(for: play).compactMap { language in
        guard let first = language.files.first else { return nil }
        return Track(id: first.id, label: language.label, lang: language.lang, selected: active != nil && language.files.contains { $0.id == active })
    }
}

/// The words that can be read: the film's own, then the files that add a language it lacks.
@MainActor
func linesOf(_ seen: Seen) -> [Track] {
    let files = sidecarTracks(seen.play), own = oneOfEach(seen.text)
    let kept = files.contains(where: \.selected) ? own.map { var off = $0; off.selected = false; return off } : own
    return kept + files.filter { file in !own.contains { $0.lang == file.lang } }
}

@MainActor
func choicesOf(_ seen: Seen) -> [Choice] {
    let sounds = oneOfEach(seen.audio), lines = linesOf(seen), reading = lines.first(where: \.selected)
    var out: [Choice] = []
    if let sound = sounds.first(where: \.selected) ?? sounds.first, sounds.count >= 2 || !lines.isEmpty {
        let name = nameOf(sound, seen.language)
        let same = lines.first { $0.lang == sound.lang } ?? lines.first { $0.lang == seen.language }
        out.append(Choice(word: name, audio: sound, ticked: reading == nil))
        if let same {
            out.append(Choice(
                word: seen.say("player.with_subtitles").fill("audio", name), audio: sound, text: same, ticked: reading?.id == same.id
            ))
        }
        if sounds.count > 1 || lines.count > 1 {
            out.append(Choice(word: seen.say("player.other"), ticked: reading != nil && reading?.id != same?.id, leads: .panel))
        }
    } else if !lines.isEmpty {
        out.append(Choice(word: seen.say("player.subtitles"), ticked: reading != nil, leads: .panel))
    }
    if activeSidecarHasMultipleFiles(for: seen.play) {
        out.append(Choice(word: seen.say("player.next_subtitle"), leads: .nextFile))
    }
    if !isLive(seen) {
        let rate = currentRatePercent(for: seen.play)
        out.append(Choice(word: "\(seen.say("player.speed")) \(number(playbackRateLabel(rate)))", ticked: rate != 100, leads: .panel))
    }
    return out
}

extension Seen {
    @MainActor
    func windowNow(_ kinds: Set<WindowKind>) -> TimeWindow? {
        play?.windows.first { kinds.contains($0.kind) && positionMs >= Int64($0.startMs) && positionMs < Int64($0.endMs) }
    }
}
