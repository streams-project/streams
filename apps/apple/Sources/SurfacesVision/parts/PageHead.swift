import SurfacesShared
import SwiftUI

/// The top of a page that is not made of titles: the way back, what the page is, and a line on it.
struct PageHead: SwiftUI.View {
    let title: String
    var help = ""
    let backWord: String
    let page: Page
    var back: (() -> Void)?

    var body: some SwiftUI.View {
        HStack(alignment: .top, spacing: 16) {
            if let back { RoundButton(icon: "icon_back", says: backWord, act: back) }
            VStack(alignment: .leading, spacing: 4) {
                Text(title).brand(page.of(44), 700).foregroundStyle(Ink)
                    .frame(minHeight: Reach.target)
                    .accessibilityAddTraits(.isHeader)
                if !help.isEmpty {
                    Text(help).brand(page.of(30)).foregroundStyle(InkSoft).fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, page.edge)
        .padding(.top, 24)
    }
}

/// One place to choose in the column at the leading side. The chosen one is filled and says so.
struct PickLine: SwiftUI.View {
    let word: String
    var icon: String?
    let chosen: Bool
    let chosenWord: String
    let page: Page
    let act: () -> Void

    var body: some SwiftUI.View {
        let ink = chosen ? Back : Ink
        Button(action: act) {
            HStack(spacing: 14) {
                if let icon { Icon(icon, 22, tint: ink).decoration() }
                Text(word).brand(page.of(30), chosen ? 700 : 500).foregroundStyle(ink)
                    .multilineTextAlignment(page.narrow ? .center : .leading)
                if !page.narrow { Spacer(minLength: 0) }
            }
            .padding(.horizontal, page.narrow ? 10 : 22)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, minHeight: Reach.target)
            .background(chosen ? Ink : .clear, in: Capsule())
        }
        .buttonStyle(.plain)
        .reachable(says: word, state: chosen ? chosenWord : "", corner: Reach.target / 2)
    }
}

/// A line of a list: what it is, how it stands now, and what a press does, if anything.
struct ListRow: SwiftUI.View {
    let label: String
    var value = ""
    var ticked: Bool?
    let page: Page
    var act: (() -> Void)?

    var body: some SwiftUI.View {
        if let act {
            Button(action: act) { drawn }
                .buttonStyle(.plain)
                .reachable(says: label, state: value, corner: Round.field)
        } else {
            drawn
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(label)
                .accessibilityValue(value)
        }
    }

    private var drawn: some SwiftUI.View {
        HStack(spacing: 14) {
            if let ticked { Icon("icon_check", 20, tint: Ink).opacity(ticked ? 1 : 0).decoration() }
            Text(label).brand(page.of(30), ticked == true ? 700 : 500).foregroundStyle(Ink).multilineTextAlignment(.leading)
            Spacer(minLength: 16)
            if !value.isEmpty, ticked == nil {
                Text(value).brand(page.of(30)).foregroundStyle(Muted).multilineTextAlignment(.trailing)
            }
        }
        .padding(.horizontal, 22)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, minHeight: Reach.target)
        .background(act == nil ? .clear : Raised, in: shapeOf(Round.field))
    }
}

/// A column of places at the leading side and the chosen one beside it, as the television's
/// settings and help stand. In a narrow window the choices wrap above the content.
struct Columns<Places: SwiftUI.View, Shown: SwiftUI.View>: SwiftUI.View {
    let page: Page
    @ViewBuilder let places: () -> Places
    @ViewBuilder let shown: () -> Shown

    var body: some SwiftUI.View {
        if page.narrow {
            VStack(alignment: .leading, spacing: 20) {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 156), spacing: 8)], spacing: 6) {
                    places()
                }
                .padding(.horizontal, page.edge)
                right.padding(.horizontal, page.edge)
            }
        } else {
            HStack(alignment: .top, spacing: page.of(60)) {
                ScrollView { VStack(alignment: .leading, spacing: 4) { places() }.padding(.bottom, page.edge) }
                    .scrollIndicators(.hidden)
                    .frame(width: page.of(480))
                right
            }
            .padding(.horizontal, page.edge)
        }
    }

    private var right: some SwiftUI.View {
        ScrollView {
            VStack(alignment: .leading, spacing: 8) { shown() }
                .frame(maxWidth: 900, alignment: .leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.bottom, page.edge)
        }
        .scrollIndicators(.hidden)
    }
}

/// Starts a field at the side its page's language starts.
///
/// A field left to itself starts at the side of the language the app was built in, whatever the page
/// says, so an Arabic page had its prompt at the far end from the picture that opens the field. The
/// side is therefore named outright, and the field is held left to right so that the name means one side.
private struct LanguageStart: ViewModifier {
    @Environment(\.layoutDirection) private var way

    func body(content: Content) -> some SwiftUI.View {
        content
            .multilineTextAlignment(way == .rightToLeft ? .trailing : .leading)
            .environment(\.layoutDirection, .leftToRight)
    }
}

extension SwiftUI.View {
    func startsWithTheLanguage() -> some SwiftUI.View { modifier(LanguageStart()) }
}

/// A line to type in, with the system's own keyboard behind it.
struct Field: SwiftUI.View {
    @Binding var text: String
    let word: String
    var hidden = false
    let page: Page
    var done: () -> Void = {}

    var body: some SwiftUI.View {
        Group {
            if hidden {
                SecureField("", text: $text, prompt: Text(word).foregroundStyle(Muted))
            } else {
                TextField("", text: $text, prompt: Text(word).foregroundStyle(Muted))
            }
        }
        .font(BrandFont.of(page.of(30), 500))
        .foregroundStyle(Ink)
        .startsWithTheLanguage()
        .textFieldStyle(.plain)
        .autocorrectionDisabled()
        .onSubmit(done)
        .accessibilityLabel(word)
        .padding(.horizontal, 22)
        .frame(minHeight: Reach.target)
        .background(Quiet, in: shapeOf(Round.field))
    }
}
