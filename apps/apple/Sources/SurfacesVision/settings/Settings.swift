import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftUI

/// The television's sections in its order, with the rows of the chosen one beside them.
struct SettingsPage: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @State private var place = SettingsPlace.playback
    @State private var kept = SettingsKept()
    @State private var picking: SettingsMove?
    @State private var asking: SettingsAsk?
    @State private var refused: String?

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            VStack(alignment: .leading, spacing: 24) {
                if let picking {
                    let title = seen.say(picking == .audioLanguage ? "settings.audio_language" : "settings.subtitle_language")
                    PageHead(title: title, backWord: seen.say("common.back"), page: page) { self.picking = nil }
                    languages(picking, page)
                } else {
                    PageHead(
                        title: seen.say("settings.title"), help: refused ?? seen.say("settings.intro_here"),
                        backWord: seen.say("common.back"), page: page, back: shell.back
                    )
                    Columns(page: page) {
                        ForEach(SettingsPlace.allCases, id: \.self) { each in
                            PickLine(word: seen.say(each.rawValue), chosen: each == place, chosenWord: seen.say("say.chosen"), page: page) {
                                place = each
                                kept.cleared = false
                                refused = nil
                            }
                        }
                    } shown: {
                        ForEach(Array(settingsRows(place, kept, seen.words, language: seen.language).enumerated()), id: \.offset) { _, row in
                            ListRow(label: row.label, value: row.value, page: page, act: row.move.map { move in { press(move) } })
                        }
                        if place == .subtitles { SubtitlePreview(kept: kept, word: seen.say("settings.subtitle_preview"), page: page) }
                    }
                }
            }
            .behind(asking != nil, leave: { asking = nil }) {
                if let asking {
                    Asked(
                        words: seen.say(asking.words.ask), page: page, yes: seen.say(asking.words.yes), no: seen.say("common.cancel"),
                        careful: true, act: { confirmed(asking) }, leave: { self.asking = nil }
                    )
                }
            }
        }
        .task { await load() }
    }

    private func languages(_ which: SettingsMove, _ page: Page) -> some SwiftUI.View {
        let audio = which == .audioLanguage
        let chosen = audio ? (kept.audio.flatMap { $0.isEmpty ? nil : $0 } ?? seen.language) : (kept.reading ?? "")
        let off = audio ? [] : [Language.with { $0.code = ""; $0.dir = .ltr; $0.name = seen.say("settings.off") }]
        return LanguageGrid(list: off + kept.languages, chosen: chosen, chosenWord: seen.say("say.chosen"), page: page) { code in
            if audio { kept.audio = code } else { kept.reading = code.isEmpty ? nil : code }
            set(audio ? .audioLanguage : .subtitleLanguage, code)
            picking = nil
        }
    }

    private func set(_ key: SettingKey, _ value: String) {
        shell.act(.command(ActionCommand(command: .setting(CommandSetting(key: key, value: value)))))
    }

    private func press(_ move: SettingsMove) {
        switch move {
        case .autoplayNext:
            kept.autoplayNext.toggle()
            set(.autoplayNext, String(kept.autoplayNext))
        case .autoplayPreviews:
            kept.autoplayPreviews.toggle()
            set(.autoplayPreviews, String(kept.autoplayPreviews))
        case .audioLanguage, .subtitleLanguage: picking = move
        case .subtitleSize:
            kept.size = ["0": "1", "1": "2"][kept.size] ?? "0"
            set(.subtitleStyle, kept.style)
        case .subtitleColour:
            kept.colour = kept.yellow ? "#ffffff" : "#ffff00"
            set(.subtitleStyle, kept.style)
        case .subtitleGround:
            kept.ground = kept.ground == "black" ? "none" : "black"
            set(.subtitleStyle, kept.style)
        case .pair: shell.go(Address.activate)
        case .ask(let what): asking = what
        }
    }

    private func confirmed(_ what: SettingsAsk) {
        asking = nil
        refused = nil
        switch what {
        case .clearHistory:
            kept.cleared = true
            shell.act(.command(ActionCommand(command: .clearHistory(CommandClearHistory()))))
        case .removeDevice(let id):
            let plain = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: "-._~"))
            remove("/v1/devices?id=" + (id.addingPercentEncoding(withAllowedCharacters: plain) ?? id))
        case .removeOthers: remove("/v1/devices")
        case .signOutEverywhere: shell.act(.signOut(ActionSignOut(everywhere: true)))
        }
    }

    private func remove(_ path: String) {
        Task {
            if await shell.write("DELETE", path) == nil { refused = seen.say("error.no_server") }
            await devices()
        }
    }

    private func devices() async {
        if let got = await shell.read("/v1/devices").flatMap({ try? DeviceList(serializedBytes: $0) }) { kept.devices = got.devices }
    }

    private func load() async {
        async let languages = shell.read("/v1/languages")
        async let settings = shell.read("/v1/profiles/me/settings")
        async let account = shell.read("/v1/account")
        if let got = await languages.flatMap({ try? LanguageList(serializedBytes: $0) }) { kept.languages = got.languages }
        if let got = await settings.flatMap({ try? ProfileSettings(serializedBytes: $0) }) { kept.take(got) }
        if let got = await account.flatMap({ try? Account(serializedBytes: $0) }) { kept.account = got }
        await devices()
    }
}

/// Every language by its own name, with the chosen one ticked.
struct LanguageGrid: SwiftUI.View {
    let list: [Language]
    let chosen: String
    let chosenWord: String
    let page: Page
    let pick: (String) -> Void

    var body: some SwiftUI.View {
        ScrollView {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 240), spacing: 12)], spacing: 12) {
                ForEach(list, id: \.code) { one in
                    let on = one.code == chosen
                    Button { pick(one.code) } label: {
                        HStack(spacing: 12) {
                            Icon("icon_check", 20, tint: Ink).opacity(on ? 1 : 0).decoration()
                            Text(one.name).brand(page.of(30), on ? 700 : 500).foregroundStyle(Ink)
                            Spacer(minLength: 0)
                        }
                        .padding(.horizontal, 18)
                        .frame(minHeight: Reach.target)
                        .background(on ? Quiet : Raised, in: shapeOf(Round.field))
                    }
                    .buttonStyle(.plain)
                    .reachable(says: one.name, state: on ? chosenWord : "", corner: Round.field)
                }
            }
            .padding(.horizontal, page.edge)
            .padding(.bottom, page.edge)
        }
    }
}
