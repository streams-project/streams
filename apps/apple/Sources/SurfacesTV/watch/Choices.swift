import Contract
import Foundation
import Ports
import SurfacesShared

/// One choice under the bar: a sound, with or without subtitles, speed, or the way to the full lists.
struct Choice {
    let word: String
    let audio: Track?
    let text: Track?
    let ticked: Bool
    var other = false
    var speed = false
    var nextSubtitle = false
}

/// True when playback is an active live stream with no finite duration (`Watch.kt:252-265`).
@MainActor
func isLiveStream(_ seen: Seen) -> Bool {
    guard let state = seen.play?.state else { return false }
    switch state {
    case .resolving, .starting, .failed: return false
    default: return seen.lengthMs <= 0
    }
}

extension Track {
    /// True for the track in play.
    var playing: Bool { selected == true }
}

/// What a viewer reads for a track: its language, as sources often label tracks for machines.
func nameOf(_ track: Track, _ language: String) -> String {
    if track.hasLang, let word = Locale(identifier: language).localizedString(forLanguageCode: track.lang), !word.isEmpty {
        return word.prefix(1).uppercased() + word.dropFirst()
    }
    if track.hasLabel, !track.label.isEmpty { return track.label }
    return track.id
}

/// One line per language, keeping the track in play when several share a language.
func oneOfEach(_ tracks: [Track]) -> [Track] {
    var order: [String] = []
    var groups: [String: [Track]] = [:]
    for track in tracks {
        let key = track.hasLang ? track.lang : track.id
        if groups[key] == nil { order.append(key) }
        groups[key, default: []].append(track)
    }
    return order.compactMap { key in groups[key].flatMap { same in same.first { $0.playing } ?? same.first } }
}

/// The stream's own subtitles, then the server's files for languages the stream lacks.
@MainActor
func linesOf(_ seen: Seen, _ files: [Track]) -> [Track] {
    let own = oneOfEach(seen.text)
    let chosen = files.contains { $0.playing }
    let kept = chosen ? own.map { var off = $0; off.selected = false; return off } : own
    return kept + files.filter { file in !own.contains { $0.lang == file.lang } }
}

/// The short list: this sound alone, this sound with its subtitles, speed, and everything else.
@MainActor
func choicesOf(_ seen: Seen, _ files: [Track]) -> [Choice] {
    let sounds = oneOfEach(seen.audio)
    let lines = linesOf(seen, files)
    var out: [Choice] = []
    if let sound = sounds.first(where: { $0.playing }) ?? sounds.first,
       sounds.count >= 2 || !lines.isEmpty {
        let reading = lines.first { $0.playing }
        let name = nameOf(sound, seen.language)
        let same = lines.first { $0.lang == sound.lang } ?? lines.first { $0.lang == seen.language }
        out.append(Choice(word: name, audio: sound, text: nil, ticked: reading == nil))
        if let same {
            let word = seen.say("player.with_subtitles").fill("audio", name)
            out.append(Choice(word: word, audio: sound, text: same, ticked: reading?.id == same.id))
        }
        let elsewhere = reading != nil && reading?.id != same?.id
        if sounds.count > 1 || lines.count > 1 {
            out.append(Choice(word: seen.say("player.other"), audio: nil, text: nil, ticked: elsewhere, other: true))
        }
    } else if !lines.isEmpty {
        out.append(Choice(word: seen.say("player.subtitles"), audio: nil, text: nil, ticked: lines.contains { $0.playing }, other: true))
    }
    if activeSidecarHasMultipleFiles(for: seen.play) {
        out.append(Choice(word: seen.say("player.next_subtitle"), audio: nil, text: nil, ticked: false, nextSubtitle: true))
    }
    if !isLiveStream(seen) {
        let ratePercent = currentRatePercent(for: seen.play)
        let speedWord = seen.say("player.speed")
        let rateText = number(playbackRateLabel(ratePercent))
        let speedLabel = speedWord.isEmpty ? rateText : "\(speedWord) \(rateText)"
        out.append(Choice(word: speedLabel, audio: nil, text: nil, ticked: ratePercent != 100, speed: true))
    }
    return out
}
