import Contract
import Foundation
import SurfacesShared
import SwiftUI

enum SettingsPlace: String, CaseIterable {
    case playback = "settings.playback"
    case languages = "settings.languages"
    case subtitles = "settings.subtitles"
    case history = "settings.history"
    case devices = "settings.devices"
    case account = "settings.account"
    case about = "settings.about"
}

/// What a row of the settings does when it is pressed.
enum SettingsMove: Equatable {
    case autoplayNext, autoplayPreviews
    case audioLanguage, subtitleLanguage
    case subtitleSize, subtitleColour, subtitleGround
    case pair
    case ask(SettingsAsk)
}

/// The moves that cannot be taken back, which are asked about first.
enum SettingsAsk: Equatable {
    case clearHistory, removeDevice(String), removeOthers, signOutEverywhere

    var words: (ask: String, yes: String) {
        switch self {
        case .clearHistory: ("settings.clear_history.ask", "settings.clear_history")
        case .removeDevice: ("settings.device_remove.ask", "settings.device_remove")
        case .removeOthers: ("settings.devices_sign_out_others.ask", "settings.devices_sign_out_others")
        case .signOutEverywhere: ("settings.sign_out_everywhere.ask_here", "settings.sign_out_everywhere")
        }
    }
}

struct SettingsRow: Equatable {
    let label: String
    var value = ""
    var move: SettingsMove?
}

/// Everything the settings page knows, as it stands now.
struct SettingsKept {
    var autoplayNext = true
    var autoplayPreviews = true
    var audio: String?
    var reading: String?
    var size = "1"
    var colour = "#ffffff"
    var ground = "none"
    var cleared = false
    var languages: [Language] = []
    var devices: [DeviceSession] = []
    var account: Account?

    var yellow: Bool { ["#ffff00", "#ffd54f", "yellow"].contains(colour.lowercased()) }
    var style: String { "{\"size\":\"\(size)\",\"color\":\"\(colour)\",\"background\":\"\(ground)\"}" }

    mutating func take(_ got: ProfileSettings) {
        autoplayNext = got.autoplayNext
        autoplayPreviews = got.autoplayPreviews
        audio = got.hasAudioLanguage ? got.audioLanguage : nil
        reading = got.hasSubtitleLanguage ? got.subtitleLanguage : nil
        size = got.subtitleStyle["size"] ?? size
        colour = got.subtitleStyle["color"] ?? colour
        ground = got.subtitleStyle["background"] ?? ground
    }
}

func settingsRows(_ place: SettingsPlace, _ kept: SettingsKept, _ words: [String: String], language: String) -> [SettingsRow] {
    func say(_ key: String) -> String { words["settings." + key] ?? "" }
    func name(_ code: String?) -> String? { code.flatMap { code in code.isEmpty ? nil : kept.languages.first { $0.code == code }?.name ?? code } }
    return switch place {
    case .playback: [
        SettingsRow(label: say("autoplay_next"), value: say(kept.autoplayNext ? "on" : "off"), move: .autoplayNext),
        SettingsRow(label: say("autoplay_previews"), value: say(kept.autoplayPreviews ? "on" : "off"), move: .autoplayPreviews),
    ]
    case .languages: [
        SettingsRow(label: say("audio_language"), value: name(kept.audio) ?? name(language) ?? language, move: .audioLanguage),
        SettingsRow(label: say("subtitle_language"), value: name(kept.reading) ?? say("off"), move: .subtitleLanguage),
    ]
    case .subtitles: [
        SettingsRow(label: say("subtitle_size"), value: say(["0": "size_small", "2": "size_large"][kept.size] ?? "size_medium"), move: .subtitleSize),
        SettingsRow(label: say("subtitle_color"), value: say(kept.yellow ? "color_yellow" : "color_white"), move: .subtitleColour),
        SettingsRow(label: say("subtitle_background"), value: say(kept.ground == "black" ? "bg_black" : "bg_none"), move: .subtitleGround),
    ]
    case .history: [
        SettingsRow(label: say("clear_history"), value: kept.cleared ? say("cleared") : "", move: .ask(.clearHistory)),
    ]
    case .devices:
        kept.devices.map { device in
            SettingsRow(
                label: "\(device.name) (\(device.class.word))" + (device.current ? " · " + say("device_this") : ""),
                value: momentWords(Int64(device.lastSeenMs)),
                move: device.current ? nil : .ask(.removeDevice(device.id))
            )
        } + [
            SettingsRow(label: say("devices_sign_out_others"), move: .ask(.removeOthers)),
            SettingsRow(label: say("pair_tv"), move: .pair),
        ]
    case .account: [
        SettingsRow(label: say("account_email"), value: kept.account?.email ?? ""),
        SettingsRow(
            label: say("account_name"),
            value: [kept.account?.firstName, kept.account?.lastName].compactMap { $0 }.joined(separator: " ").trimmingCharacters(in: .whitespaces)
        ),
    ]
    case .about: [
        SettingsRow(label: say("sign_out_everywhere"), move: .ask(.signOutEverywhere)),
    ]
    }
}

/// How words over a film will look, as the three rows above it are set. Said by those rows, so a
/// reader passes over it.
struct SubtitlePreview: SwiftUI.View {
    let kept: SettingsKept
    let word: String
    let page: Page

    var body: some SwiftUI.View {
        let look = SubtitleStyleConfig(from: ["size": kept.size, "color": kept.colour, "background": kept.ground])
        Text(word)
            .brand(page.of(34) * look.fontScale, 600)
            .foregroundStyle(look.foregroundColor)
            .padding(.horizontal, 14).padding(.vertical, 6)
            .background(look.hasSolidBackground ? Color.black.opacity(0.9) : .clear, in: shapeOf(Round.chip))
            .frame(maxWidth: .infinity, minHeight: 110)
            .background(Raised, in: shapeOf(Round.field))
            .padding(.top, 12)
            .decoration()
    }
}
