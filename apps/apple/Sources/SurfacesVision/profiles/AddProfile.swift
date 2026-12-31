import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftUI

/// A profile as it is being made or changed, large beside what changes it.
struct ProfileCard: SwiftUI.View {
    let pictures: Pictures
    let person: Profile
    let server: String
    var under = ""
    /// False while the profile has no name yet and only its picture stands.
    var named = true
    let page: Page

    var body: some SwiftUI.View {
        let silent = !named && under.isEmpty
        VStack(spacing: 14) {
            ProfileAvatar(pictures: pictures, profile: person, server: server, size: page.of(300), cornerRadius: Round.face(page.of(300)))
            Text(person.name).brand(page.of(40), 700).foregroundStyle(Ink).lineLimit(1).opacity(named ? 1 : 0).accessibilityHidden(!named)
            if !under.isEmpty { Text(under).brand(page.of(30)).foregroundStyle(InkSoft) }
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .combine)
        .accessibilityHidden(silent)
    }
}

/// What changes a profile at the leading side, and the profile beside it. In a narrow window the
/// profile is left out: its name and picture are already in what is being changed.
struct ProfileSides<Left: SwiftUI.View>: SwiftUI.View {
    let page: Page
    let card: ProfileCard
    @ViewBuilder let left: () -> Left

    var body: some SwiftUI.View {
        HStack(alignment: .top, spacing: page.of(60)) {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) { left() }
                    .frame(maxWidth: 560, alignment: .leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.bottom, page.edge)
            }
            .scrollIndicators(.hidden)
            if !page.narrow { card.frame(width: page.of(620)).padding(.top, page.of(60)) }
        }
        .padding(.horizontal, page.edge)
    }
}

struct AddProfile: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let nameMost: Int
    let page: Page
    let finish: () -> Void
    @State private var name = ""
    @State private var kids = false
    @State private var refused: String?
    @State private var busy = false

    private var trimmed: String { String(name.trimmingCharacters(in: .whitespacesAndNewlines).prefix(nameMost)) }

    var body: some SwiftUI.View {
        let shown = Profile.with { $0.name = trimmed.isEmpty ? "+" : trimmed; $0.kids = kids }
        VStack(alignment: .leading, spacing: 24) {
            PageHead(title: seen.say("profile.add"), help: seen.say("profile.add.help"), backWord: seen.say("common.back"), page: page, back: finish)
            ProfileSides(page: page, card: ProfileCard(pictures: shell.pictures, person: shown, server: seen.server, named: !trimmed.isEmpty, page: page)) {
                Field(text: $name, word: seen.say("profile.name"), page: page, done: create)
                if let refused { Text(refused).brand(page.of(28), 600).foregroundStyle(Ink) }
                Text(seen.say("profile.add.kids")).brand(page.of(32), 700).foregroundStyle(Ink).padding(.top, 12).accessibilityAddTraits(.isHeader)
                ForEach([false, true], id: \.self) { which in
                    let word = seen.say(which ? "profile.add.kids.yes" : "profile.add.kids.no")
                    ListRow(label: word, value: kids == which ? seen.say("say.chosen") : "", ticked: kids == which, page: page) { kids = which }
                }
                HStack(spacing: 16) {
                    Pill(word: seen.say("common.done"), first: true, page: page, act: create).disabled(busy)
                    Pill(word: seen.say("common.cancel"), page: page, act: finish)
                }
                .padding(.top, 12)
            }
        }
    }

    private func create() {
        guard !busy else { return }
        guard !trimmed.isEmpty else { return refused = seen.say("error.name") }
        busy = true
        refused = nil
        Task {
            let body = (try? ProfileCreate.with { $0.kids = kids; $0.name = trimmed }.serializedData()) ?? Data()
            let made = await shell.write("POST", "/v1/profiles", body).flatMap { try? Profile(serializedBytes: $0) }
            busy = false
            guard let made else { return refused = seen.say("error.try_again") }
            let list = await shell.read("/v1/profiles").flatMap { try? ProfileList(serializedBytes: $0).profiles }
            shell.keepAll(list ?? seen.profiles + [made])
            finish()
        }
    }
}
