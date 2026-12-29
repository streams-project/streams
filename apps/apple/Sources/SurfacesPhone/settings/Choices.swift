import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The language the app speaks to a profile in, each by its own name.
struct DisplayLanguage: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let person: Profile
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var going: String?

    var body: some View {
        let words = seen.words
        let now = going ?? (person.hasLanguage && !person.language.isEmpty ? person.language : seen.language)
        StepPage(title: words["profile.language"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            LanguageLines(shell: shell, seen: seen, held: held) { language in
                ChoiceLine(name: language.name, chosen: language.code == now) { choose(language.code) }
            }
        }
        .disabled(going != nil)
    }

    private func choose(_ code: String) {
        guard code != person.language else { return }
        going = code
        Task {
            if let why = await sendProfile(shell, seen, person.id, ProfileUpdate.with { $0.language = code }) {
                place?.say(why)
            } else if person.id == seen.active {
                shell.speak(code)
            }
            going = nil
        }
    }
}

/// The languages a profile likes to hear and to read.
struct SpokenLanguages: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var reading = false

    var body: some View {
        let words = seen.words
        let settings = held.settings.value
        let now = reading ? settings?.subtitleLanguage ?? "" : settings?.audioLanguage ?? ""
        StepPage(title: words["player.audio_subtitles"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 0) {
                    tab(words["player.audio"], false)
                    tab(words["player.subtitles"], true)
                }
                .padding(.bottom, 8)
                if reading {
                    ChoiceLine(name: words["player.subtitles_off"] ?? "", chosen: now.isEmpty) { choose("") }
                }
                LanguageLines(shell: shell, seen: seen, held: held) { language in
                    ChoiceLine(name: language.name, chosen: language.code == now) { choose(language.code) }
                }
            }
        }
        .task { if settings == nil { await held.readSettings(shell) } }
    }

    private func tab(_ word: String?, _ subtitles: Bool) -> some View {
        let on = reading == subtitles
        return Button { withAnimation(.easeOut(duration: 0.2)) { reading = subtitles } } label: {
            Text(word ?? "")
                .brand(16, on ? 700 : 500)
                .foregroundStyle(on ? .white : quietInk)
                .frame(maxWidth: .infinity, minHeight: 48)
                .overlay(alignment: .bottom) { Rectangle().fill(on ? Accent : hairline).frame(height: on ? 3 : 1) }
        }
        .buttonStyle(Pressed())
        .saysItsWords(on: on)
    }

    private func choose(_ code: String) {
        let subtitles = reading
        held.change(shell) { next in
            if subtitles { next.subtitleLanguage = code } else { next.audioLanguage = code }
        } refused: { place?.say(seen.words["error.try_again"] ?? "") }
    }
}

/// The languages the service has, or why they are not there.
private struct LanguageLines<Line: View>: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    @ViewBuilder let line: (Language) -> Line

    var body: some View {
        LazyVStack(spacing: 0) {
            if held.languages.isRefused {
                Problem(title: seen.words["error.no_server"] ?? "", action: seen.words["say.try_again"] ?? "") { Task { await held.readLanguages(shell) } }
                    .padding(.vertical, 60)
            }
            ForEach(held.languages.value ?? [], id: \.code) { line($0) }
        }
        .task { await held.readLanguages(shell) }
    }
}

/// How words under the picture look, with a picture to see them on (reference:
/// `android_subtitle_appearance`: a picture twice as wide as high, lines 57 high with 6 between).
struct SubtitleLook: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let back: () -> Void

    @Environment(Place.self) private var place: Place?

    static let sizes = ["settings.size_small", "settings.size_medium", "settings.size_large"]
    /// The two colours the player's own page offers, by the words for them.
    static let colours = [("#ffffff", "settings.color_white"), ("#ffd54f", "settings.color_yellow")]
    static let grounds = [("none", "settings.bg_none"), ("black", "settings.bg_black")]

    static func sizeWord(_ settings: ProfileSettings) -> String { sizes[SubtitleStyleConfig(from: settings.subtitleStyle).sizeIndex] }

    var body: some View {
        let words = seen.words
        let look = SubtitleStyleConfig(from: held.settings.value?.subtitleStyle)
        StepPage(title: words["settings.subtitles"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(spacing: 6) {
                SampleScene()
                    .aspectRatio(2, contentMode: .fit)
                    .overlay(alignment: .bottom) {
                        Text(words["settings.subtitle_preview"] ?? "")
                            .brand(BrandFont.fixed(17 * look.fontScale), 600)
                            .foregroundStyle(look.foregroundColor)
                            .multilineTextAlignment(.center)
                            .shadow(color: .black.opacity(look.hasSolidBackground ? 0 : 0.9), radius: 2, y: 1)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(look.hasSolidBackground ? Color.black : .clear)
                            .padding(.bottom, 14)
                            .padding(.horizontal, 12)
                    }
                    .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                    .padding(.bottom, 4)

                line(words["settings.subtitle_size"]) {
                    HStack(spacing: 2) {
                        ForEach(Self.sizes.indices, id: \.self) { size in
                            pick(on: look.sizeIndex == size, says: words[Self.sizes[size]] ?? "") {
                                // One letter at three sizes says size in any language the brand's
                                // font has an A in, and the reader hears the word for it.
                                Text(verbatim: "A").brand(BrandFont.fixed([12, 16, 21][size]), 500)
                            } go: { set("size", "\(size)") }
                        }
                    }
                }
                line(words["settings.subtitle_color"]) { choices(Self.colours, look.colorHex.lowercased(), "color", words) }
                line(words["settings.subtitle_background"]) { choices(Self.grounds, look.background.lowercased(), "background", words) }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .disabled(held.settings.value == nil)
        }
        .task { if held.settings.value == nil { await held.readSettings(shell) } }
    }

    private func line(_ name: String?, @ViewBuilder _ end: () -> some View) -> some View {
        SetLine(mark: nil, name: name ?? "", end: end)
    }

    private func choices(_ all: [(String, String)], _ now: String, _ key: String, _ words: [String: String]) -> some View {
        HStack(spacing: 2) {
            ForEach(all, id: \.0) { value, word in
                pick(on: now == value, says: nil) { Text(words[word] ?? "").brand(15, 500).lineLimit(1) } go: { set(key, value) }
            }
        }
    }

    private func pick(on: Bool, says: String?, @ViewBuilder _ label: () -> some View, go: @escaping () -> Void) -> some View {
        Button(action: go) {
            label()
                .foregroundStyle(on ? Back : .white)
                .padding(.horizontal, 12)
                .frame(minWidth: 48, minHeight: 44)
                .background(on ? Color.white : Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: Corner.chip))
        }
        .buttonStyle(Pressed())
        .modifier(PickSays(word: says, on: on))
    }

    private func set(_ key: String, _ value: String) {
        held.change(shell, { $0.subtitleStyle[key] = value }, refused: { place?.say(seen.words["error.try_again"] ?? "") })
    }
}

private struct PickSays: ViewModifier {
    let word: String?
    let on: Bool

    func body(content: Content) -> some View {
        if let word { content.says(word, on: on) } else { content.saysItsWords(on: on) }
    }
}

/// A quiet evening drawn from the brand's own colours, light enough at the foot to show whether
/// words can be read on it.
private struct SampleScene: View {
    var body: some View {
        Canvas { context, room in
            let w = room.width, h = room.height
            context.fill(
                Path(CGRect(origin: .zero, size: room)),
                with: .linearGradient(
                    Gradient(colors: [mix(Accent, Back, 0.55), mix(Accent, .white, 0.25), mix(Join, .white, 0.55)]),
                    startPoint: .zero, endPoint: CGPoint(x: 0, y: h)
                )
            )
            context.fill(Path(ellipseIn: CGRect(x: w * 0.62, y: h * 0.26, width: h * 0.3, height: h * 0.3)), with: .color(.white.opacity(0.85)))
            for (at, tone) in [(CGFloat(0.62), CGFloat(0.35)), (0.76, 0.6)] {
                var hill = Path()
                hill.move(to: CGPoint(x: 0, y: h * (at + 0.08)))
                hill.addCurve(to: CGPoint(x: w, y: h * at), control1: CGPoint(x: w * 0.3, y: h * (at - 0.22)), control2: CGPoint(x: w * 0.6, y: h * (at + 0.26)))
                hill.addLine(to: CGPoint(x: w, y: h))
                hill.addLine(to: CGPoint(x: 0, y: h))
                hill.closeSubpath()
                context.fill(hill, with: .color(mix(Accent, Back, tone)))
            }
        }
        .decoration()
    }
}

/// Whether the service can be reached from here, and how quickly (reference:
/// `android_set_check_network`: a mast 226 wide and 252 high, the words near the foot, one button).
struct CheckNetwork: View {
    let shell: Shell
    let seen: Seen
    let back: () -> Void

    private enum Found: Equatable { case nothing, looking, answered(Int), silent }
    @State private var found = Found.nothing
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        let words = seen.words
        VStack(spacing: 0) {
            PlainBar(title: words["help.check"] ?? "", backSays: words["common.back"] ?? "", back: back)
            GeometryReader { page in
                ScrollView(.vertical, showsIndicators: false) {
                    VStack(spacing: 0) {
                        Spacer(minLength: 24)
                        AntennaShape()
                            .stroke(ink, style: StrokeStyle(lineWidth: 6, lineCap: .round))
                            .frame(width: 226, height: min(252, page.size.height * 0.4))
                            .opacity(found == .looking && !still ? 0.45 : 1)
                            .animation(found == .looking && !still ? .easeInOut(duration: 0.7).repeatForever(autoreverses: true) : .easeOut(duration: 0.2), value: found)
                            .decoration()
                        Spacer(minLength: 24)
                        Text(words["help.network"] ?? "").brand(20, 600).foregroundStyle(.white)
                        Text(line(words))
                            .brand(16, 400)
                            .foregroundStyle(quietInk)
                            .multilineTextAlignment(.center)
                            .padding(.top, 14)
                            .padding(.horizontal, 24)
                        LightButton(word: words[found == .looking ? "say.loading" : found == .nothing ? "help.check" : "say.try_again"] ?? "", go: look)
                            .disabled(found == .looking)
                            .padding(.top, 28)
                            .padding(.bottom, 40)
                    }
                    .frame(maxWidth: .infinity, minHeight: page.size.height)
                }
                .scrollBounceBehavior(.basedOnSize)
            }
        }
        .background(Back.ignoresSafeArea())
    }

    private var ink: Color {
        switch found {
        case .answered: Accent
        case .silent: Join
        default: Color.white.opacity(0.28)
        }
    }

    private func line(_ words: [String: String]) -> String {
        switch found {
        case .nothing, .looking: words["help.check.hint"] ?? ""
        case .answered(let ms): (words["help.check.ok"] ?? "").fill("brand", seen.brand).fill("ms", number(ms))
        case .silent: (words["help.check.fail"] ?? "").fill("brand", seen.brand)
        }
    }

    private func look() {
        found = .looking
        let from = ContinuousClock.now
        Task {
            let answer = await shell.read("/v1/ready")
            let took = from.duration(to: .now)
            let ms = Int(took.components.seconds) * 1000 + Int(took.components.attoseconds / 1_000_000_000_000_000)
            found = answer == nil ? .silent : .answered(max(1, ms))
            AccessibilityNotification.Announcement(line(seen.words)).post()
        }
    }
}
