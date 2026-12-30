import Contract
import Ports
import SurfacesShared
import SwiftUI

extension Profile: Identifiable {}

func macCanAddProfile(count: Int, hello: Hello?) -> Bool {
    let limits = hello.flatMap { $0.hasLimits ? $0.limits : nil }
    return count < (limits.flatMap { $0.hasProfilesMax ? Int($0.profilesMax) : nil } ?? 5)
}

/// Where the faces stand in a window: the website's own measures (`.gate`, `.people`, `.person`).
struct MacGateStand: Equatable {
    static let over: CGFloat = 88
    static let under: CGFloat = 56
    let side: CGFloat
    let gap: CGFloat
    let heading: CGFloat
    /// Under the question.
    let first: CGFloat
    /// How many faces stand in one row.
    let across: Int

    init(width: CGFloat, count: Int) {
        side = width < 940 ? 120 : 152
        gap = width < 600 ? 18 : 32
        first = width < 600 ? 32 : 44
        heading = min(48, max(28, width * 0.06))
        let room = width - 2 * macPageMargin(for: width)
        across = max(1, min(max(1, count), Int((room + gap) / (side + gap))))
    }

    /// The places in rows, the last one as short as it comes.
    func rows(_ count: Int) -> [Range<Int>] {
        stride(from: 0, to: count, by: across).map { $0..<min(count, $0 + across) }
    }
}

struct MacProfilesView: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    /// What the account pages sent the viewer here for, and the way back to them when it is done.
    var sent: MacSent?
    var goBack: () -> Void = {}

    @State private var managing = false
    @State private var hoveredId: String?
    @State private var pinTarget: Profile?
    /// The profile whose own settings are open, in the place of the faces.
    @State var opened: String?
    @State private var showAdd = false
    @State private var hello: Hello?

    private var pinDigits: Int {
        hello.flatMap { $0.hasLimits && $0.limits.hasPinDigits ? Int($0.limits.pinDigits) : nil } ?? 4
    }

    var body: some SwiftUI.View {
        Group {
            // A profile the account no longer has leaves the faces where they were.
            if let person = seen.profiles.first(where: { $0.id == opened }) {
                MacProfileSettings(shell: shell, seen: seen, person: person, pinDigits: pinDigits) {
                    if sent?.goesBack == true { goBack() } else { opened = nil }
                }
            } else {
                faces
            }
        }
        .task {
            hello = await shell.read("/v1/hello").flatMap { try? Hello(serializedBytes: $0) }
        }
        .onAppear {
            switch sent {
            case .profile(let id): opened = id
            case .add: showAdd = true
            case .enter(let id): pinTarget = seen.profiles.first { $0.id == id }
            case .manage: managing = true
            case nil: break
            }
        }
    }

    private var covered: Bool { pinTarget != nil || showAdd }

    private var faces: some SwiftUI.View {
        ZStack {
            question.disabled(covered).accessibilityHidden(covered)
            if let pinTarget {
                MacPinCard(shell: shell, seen: seen, profile: pinTarget, digits: pinDigits) {
                    self.pinTarget = nil
                    if case .enter = sent { goBack() }
                }
            } else if showAdd {
                MacAddProfileCard(shell: shell, seen: seen) {
                    showAdd = false
                    if sent == .add { goBack() }
                }
            }
        }
    }

    private var question: some SwiftUI.View {
        GeometryReader { geo in
            let adds = macCanAddProfile(count: seen.profiles.count, hello: hello)
            let count = seen.profiles.count + (adds ? 1 : 0)
            let stand = MacGateStand(width: geo.size.width, count: count)
            ZStack(alignment: .top) {
                Wash()
                VStack(spacing: 0) {
                    Text(managing
                         ? macFallbackWord(seen, "profiles.manage", "Manage Profiles")
                         : macFallbackWord(seen, "profiles.who", "Who's watching?"))
                        .tracking(-0.025 * stand.heading)
                        .line(stand.heading, 700, high: 1.2 * stand.heading)
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.center)
                        .accessibilityAddTraits(.isHeader)
                    VStack(spacing: 24) {
                        ForEach(stand.rows(count), id: \.lowerBound) { row in
                            HStack(alignment: .top, spacing: stand.gap) {
                                ForEach(row, id: \.self) { place in
                                    if place < seen.profiles.count {
                                        profileTile(seen.profiles[place], size: stand.side)
                                    } else {
                                        addTile(size: stand.side)
                                    }
                                }
                            }
                        }
                    }
                    .padding(.top, stand.first)
                    manage.padding(.top, 44)
                }
                .padding(.top, MacGateStand.over)
                .padding(.bottom, MacGateStand.under)
                .padding(.horizontal, macPageMargin(for: geo.size.width))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                MacEntranceBar(brand: seen.brand, rtl: seen.rtl, back: nil) { EmptyView() }
            }
        }
    }

    private var manage: some SwiftUI.View {
        Button {
            withAnimation(.easeInOut(duration: 0.18)) { managing.toggle() }
        } label: {
            HStack(spacing: 10) {
                if !managing { Icon("icon_pencil", 18, tint: .white) }
                Text(managing
                     ? macFallbackWord(seen, "common.done", "Done")
                     : macFallbackWord(seen, "profiles.manage", "Manage Profiles"))
                    .brand(15, 600)
            }
            .foregroundStyle(managing ? Back : .white)
            .padding(.horizontal, 26)
            .frame(height: 48)
            .background(
                managing ? Color.white : Color.white.opacity(hoveredId == "__manage" ? 0.20 : 0.14),
                in: MacRounded(Corner.button)
            )
            .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .onHover { over("__manage", $0) }
        .saysItsWords()
    }

    private func over(_ id: String, _ here: Bool) {
        hoveredId = here ? id : (hoveredId == id ? nil : hoveredId)
    }

    private func profileTile(_ profile: Profile, size: CGFloat) -> some SwiftUI.View {
        Button {
            if managing {
                opened = profile.id
            } else if profile.hasPin_p {
                pinTarget = profile
            } else {
                shell.act(.enterProfile(ActionEnterProfile(profile: profile.id)))
            }
        } label: {
            MacFace(name: profile.name, size: size, pointed: hoveredId == profile.id) {
                ProfileAvatar(
                    pictures: shell.pictures,
                    profile: macResolvedAvatarProfile(profile, in: seen.profiles),
                    server: seen.server,
                    size: size,
                    cornerRadius: Corner.field
                )
                if managing {
                    RoundedRectangle(cornerRadius: Corner.field, style: .continuous).fill(Back.opacity(0.56))
                    Icon("icon_pencil", 20, tint: .white)
                        .frame(width: 44, height: 44)
                        .background(Back.opacity(0.60), in: MacRounded(Corner.button))
                        .overlay(MacRounded(Corner.button).strokeBorder(Color.white.opacity(0.85), lineWidth: 1.5))
                }
            } marks: {
                if profile.hasPin_p {
                    Icon("icon_locked", 14, tint: .white)
                        .frame(width: 24, height: 24)
                        .background(Back.opacity(0.72), in: MacRounded(Corner.button))
                        .frame(maxHeight: .infinity, alignment: .top)
                }
                if profile.kids {
                    Text(macFallbackWord(seen, "profile.badge.kids", "KIDS"))
                        .brand(12, 700)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 10)
                        .frame(height: 22)
                        .background(Back.opacity(0.72), in: MacRounded(Corner.button))
                        .frame(maxHeight: .infinity, alignment: .bottom)
                }
            }
        }
        .buttonStyle(.plain)
        .onHover { over(profile.id, $0) }
        .says(says(profile))
    }

    /// What a reader says of a face: what a press will do with it, where that is not going in.
    private func says(_ profile: Profile) -> String {
        if managing { return "\(seen.say("profile.edit")): \(profile.name)" }
        guard profile.hasPin_p, let locked = seen.words["say.profile_locked"] else { return profile.name }
        return locked.fill("name", profile.name)
    }

    private func addTile(size: CGFloat) -> some SwiftUI.View {
        let word = macFallbackWord(seen, "profile.add", "Add Profile")
        return Button { showAdd = true } label: {
            MacFace(name: word, size: size, pointed: hoveredId == "__add") {
                RoundedRectangle(cornerRadius: Corner.field, style: .continuous).fill(Color.white.opacity(0.07))
                Icon("icon_plus", 44, tint: .white.opacity(0.8))
            } marks: {
                EmptyView()
            }
        }
        .buttonStyle(.plain)
        .onHover { over("__add", $0) }
        .says(word)
    }
}

/// A face and the name under it, with what is marked on the face 10 in from its end.
private struct MacFace<Face: SwiftUI.View, Marks: SwiftUI.View>: SwiftUI.View {
    let name: String
    let size: CGFloat
    let pointed: Bool
    @ViewBuilder let face: Face
    @ViewBuilder let marks: Marks

    var body: some SwiftUI.View {
        VStack(spacing: 14) {
            ZStack { face }
                .frame(width: size, height: size)
                .overlay {
                    ZStack(alignment: .trailing) { marks }
                        .padding(10)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing)
                }
                .overlay {
                    // 3 wide and 3 clear of the face.
                    RoundedRectangle(cornerRadius: Corner.field + 6, style: .continuous)
                        .strokeBorder(Color.white.opacity(pointed ? 1 : 0), lineWidth: 3)
                        .padding(-6)
                }
            Text(name)
                .brand(18, 500)
                .foregroundStyle(.white.opacity(pointed ? 1 : 0.80))
                .lineLimit(1)
                .frame(width: size, height: 24)
        }
        .contentShape(Rectangle())
        .animation(.easeOut(duration: 0.14), value: pointed)
    }
}

private struct MacPinCard: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let profile: Profile
    let digits: Int
    let onDismiss: () -> Void

    @State private var pin = ""
    /// Why the PIN did not open the profile, said in the card it was typed into.
    @State private var wrong: String?
    /// The notices said before the PIN was sent, while its answer is on the way.
    @State private var before: Int?
    @FocusState private var focus: MacEntry?

    var body: some SwiftUI.View {
        MacCardOver(width: 400, spacing: 20) {
            Text(seen.say("profile.pin.enter"))
                .line(20, 600, high: 28)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity)
                .accessibilityAddTraits(.isHeader)
            MacCodeBoxes(label: seen.say("say.pin"), digits: digits, code: $pin, focus: $focus, secret: true, submit: enter)
                .onChange(of: pin) { _, next in
                    if next.count == digits { enter() }
                }
            if let wrong { MacTrouble(words: wrong, over: 0) }
            HStack(spacing: 12) {
                MacWideButton(word: seen.say("common.done"), solid: true, act: enter)
                MacWideButton(word: seen.say("common.cancel"), act: onDismiss)
                    .keyboardShortcut(.escape, modifiers: [])
            }
        }
        .onAppear { focus = .code }
        .onChange(of: seen.notices) { _, now in
            guard let before, now > before else { return }
            self.before = nil
            wrong = seen.macNotice ?? seen.say("problem-failed")
            // Said here, so not over the page as well.
            seen.notice = nil
        }
    }

    /// The last digit sends the PIN. The card stays until the profile opens: a refusal is said in
    /// it, over empty boxes.
    private func enter() {
        focus = .code
        guard pin.count == digits else { return }
        wrong = nil
        before = seen.notices
        shell.act(.enterProfile(ActionEnterProfile(pin: pin, profile: profile.id)))
        pin = ""
    }
}

/// A profile the account does not have yet: its name, and whether it is a child's. Everything else
/// is on the new profile's own page.
private struct MacAddProfileCard: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let onDone: () -> Void

    @State private var name = ""
    @State private var kids = false
    @State private var trouble: String?
    @State private var busy = false
    @FocusState private var focus: MacEntry?

    var body: some SwiftUI.View {
        MacCardOver {
            Text(seen.say("profile.add"))
                .line(24, 600, high: 36)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)
            MacEntryField(label: seen.say("profile.name"), text: $name, entry: .name, focus: $focus, submit: add)
            Toggle(isOn: $kids) {
                Text(seen.say("profile.add.kids")).brand(16, 500).foregroundStyle(.white)
            }
            .toggleStyle(MacSwitchStyle())
            .frame(height: 48)
            if let trouble { MacTrouble(words: trouble, over: 0) }
            HStack(spacing: 12) {
                MacWideButton(word: seen.say("common.done"), solid: true, act: add).disabled(busy)
                MacWideButton(word: seen.say("common.cancel"), act: onDone)
                    .keyboardShortcut(.escape, modifiers: [])
            }
        }
        .onAppear { focus = .name }
    }

    private func add() {
        guard !busy else { return }
        let name = name.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty else {
            trouble = seen.say("error.name")
            focus = .name
            return
        }
        busy = true
        trouble = nil
        Task {
            let body = (try? ProfileCreate.with {
                $0.name = name
                $0.kids = kids
            }.serializedData()) ?? Data()
            let answer = await shell.write("POST", "/v1/profiles", body)
            busy = false
            if let made = answer.flatMap({ try? Profile(serializedBytes: $0) }) {
                shell.keepAll(seen.profiles + [made])
                onDone()
            } else {
                trouble = seen.say("problem-failed")
            }
        }
    }
}

/// Resolve a profile's default avatar in the same `sets.json` index order used by Web
/// (`apps/web/src/surfaces/door.rs`, `wears`) and Desktop (`apps/desktop/src/surfaces/gate.rs`,
/// `default_avatar_uri`) when the server carries no explicit avatar URL/path (`""` or `"default"`).
func macResolvedAvatarProfile(_ profile: Profile, in profiles: [Profile]) -> Profile {
    let raw = profile.hasAvatar ? profile.avatar.trimmingCharacters(in: .whitespacesAndNewlines) : ""
    if raw.hasPrefix("/") || raw.hasPrefix("http://") || raw.hasPrefix("https://") {
        return profile
    }
    let place = profiles.firstIndex(where: { $0.id == profile.id }) ?? 0
    let adults = [
        "/avatars/orange.webp",
        "/avatars/yellow.webp",
        "/avatars/sky.webp",
        "/avatars/violet.webp",
        "/avatars/grey.webp",
        "/avatars/pink.webp",
    ]
    let kids = [
        "/avatars/moss.webp",
        "/avatars/lime.webp",
        "/avatars/fern.webp",
        "/avatars/leaf.webp",
    ]
    var resolved = profile
    resolved.avatar = profile.kids ? kids[place % kids.count] : adults[place % adults.count]
    return resolved
}
