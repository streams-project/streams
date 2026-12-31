import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

enum HelpPlace: String, CaseIterable {
    case member = "help.member"
    case device = "help.device"
    case network = "help.network"
    case centre = "help.centre"
    case settings = "help.settings"
    case contact = "help.contact"
    case check = "help.check"
    case reload = "help.reload"
    case signOut = "menu.sign_out"
}

/// The television's lines, less "Go back", which is the button at the top of the page here.
func helpPlaces(signedIn: Bool, kids: Bool) -> [HelpPlace] {
    HelpPlace.allCases.filter {
        switch $0 {
        case .member, .signOut: signedIn
        case .settings: signedIn && !kids
        default: true
        }
    }
}

struct GetHelp: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @State private var place: HelpPlace?
    @State private var centre = false
    @State private var asking = false
    @State private var checked: String?
    @State private var checking = false
    @State private var account: Account?
    @State private var hello: Hello?

    var body: some SwiftUI.View {
        let signedIn = !seen.profiles.isEmpty
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            if centre {
                HelpCentre(shell: shell, seen: seen, page: page) { centre = false }
            } else {
                body(page, signedIn)
                    .behind(asking, leave: { asking = false }) {
                        Asked(
                            words: seen.say("menu.sign_out.ask_here"), page: page,
                            yes: seen.say("menu.sign_out"), no: seen.say("common.cancel"), careful: true,
                            act: { shell.act(.signOut(ActionSignOut(everywhere: false))) }, leave: { asking = false }
                        )
                    }
            }
        }
        .task(id: signedIn) {
            if signedIn { account = await shell.read("/v1/account").flatMap { try? Account(serializedBytes: $0) } }
        }
        .task { hello = await shell.read("/v1/hello").flatMap { try? Hello(serializedBytes: $0) } }
    }

    private func body(_ page: Page, _ signedIn: Bool) -> some SwiftUI.View {
        let person = personHere(seen)
        let places = helpPlaces(signedIn: signedIn, kids: person?.kids == true)
        let here = place.flatMap { places.contains($0) ? $0 : nil } ?? places.first ?? .device
        return VStack(alignment: .leading, spacing: 24) {
            PageHead(title: seen.say("menu.help"), backWord: seen.say("common.back"), page: page, back: shell.back)
            Columns(page: page) {
                ForEach(places, id: \.self) { each in
                    PickLine(word: seen.say(each.rawValue), chosen: each == here, chosenWord: seen.say("say.chosen"), page: page) { place = each }
                }
            } shown: {
                shown(here, person, page)
            }
        }
    }

    @ViewBuilder
    private func shown(_ here: HelpPlace, _ person: Profile?, _ page: Page) -> some SwiftUI.View {
        switch here {
        case .member:
            fact("help.profile_name", person?.name ?? "", page)
            fact("help.account_email", account?.email ?? "", page)
            fact("help.language", Locale(identifier: seen.language).localizedString(forLanguageCode: seen.language) ?? seen.language, page)
        case .device:
            fact("help.app_version", Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "", page)
            #if canImport(UIKit)
            fact("help.software", "\(UIDevice.current.systemName) \(UIDevice.current.systemVersion)", page)
            fact("help.model", UIDevice.current.model, page)
            #endif
        case .network:
            fact("help.server", seen.server, page)
        case .centre:
            hint(seen.say("help.centre.hint"), page)
            Pill(word: seen.say("help.centre"), first: true, page: page) { centre = true }
        case .settings:
            hint(seen.say("help.settings.hint"), page)
            Pill(word: seen.say("help.settings"), first: true, page: page) { shell.go(Address.settings) }
        case .contact:
            if let address = hello?.brand.supportEmail, !address.isEmpty {
                fact("help.contact.hint", address, page)
            } else {
                hint(seen.say("help.contact.none"), page)
            }
        case .check:
            hint(checked ?? seen.say("help.check.hint"), page)
            Pill(word: seen.say("help.check"), first: true, page: page) { check() }.disabled(checking)
        case .reload:
            hint(seen.say("help.reload.hint"), page)
            Pill(word: seen.say("help.reload"), first: true, page: page) { shell.go(Address.start) }
        case .signOut:
            hint(seen.say("help.sign_out.hint"), page)
            Pill(word: seen.say("menu.sign_out"), first: true, page: page) { asking = true }
        }
    }

    private func fact(_ key: String, _ value: String, _ page: Page) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 4) {
            Text(seen.say(key)).brand(page.of(30), 700).foregroundStyle(Ink)
            Text(value).brand(page.of(28)).foregroundStyle(Muted).textSelection(.enabled)
        }
        .padding(.vertical, 8)
        .accessibilityElement(children: .combine)
    }

    private func hint(_ words: String, _ page: Page) -> some SwiftUI.View {
        Text(words).brand(page.of(30)).lines(page.of(30), page.of(44)).foregroundStyle(InkSoft)
            .frame(maxWidth: 640, alignment: .leading)
            .padding(.vertical, 12)
    }

    private func check() {
        checking = true
        let start = Date()
        Task {
            let answered = await shell.read("/v1/ready") != nil
            let took = max(1, Int(Date().timeIntervalSince(start) * 1000))
            checked = seen.say(answered ? "help.check.ok" : "help.check.fail").fill("brand", seen.brand).fill("ms", took)
            checking = false
        }
    }
}
