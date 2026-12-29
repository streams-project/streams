import Contract
import Ports
import SurfacesShared
import SwiftUI

/// A cross in a grey disc: the way out of a sheet (reference: a 32 disc).
struct RoundClose: View {
    let says: String
    var size: CGFloat = 32
    var fill: Color = Color.white.opacity(0.14)
    var ink: Color = .white
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            CrossShape()
                .stroke(ink, style: StrokeStyle(lineWidth: size > 40 ? 2.5 : 1.8, lineCap: .round))
                .frame(width: size * 0.34, height: size * 0.34)
                .frame(width: size, height: size)
                .background(fill, in: Circle())
                .frame(width: max(44, size), height: max(44, size))
                .contentShape(Circle())
        }
        .buttonStyle(Pressed())
        // The cross is two lines on a canvas: there is nothing here for a reader to gather.
        .says(says)
    }
}

struct CrossShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.minX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
        path.move(to: CGPoint(x: rect.minX, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.minY))
        return path
    }
}

/// An arrow head pointing on, at the end of a row that opens another page.
struct Onward: View {
    var size: CGFloat = 14
    var ink: Color = .white

    var body: some View {
        OnwardShape()
            .stroke(ink, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
            .frame(width: size / 2, height: size)
            .flipsForRightToLeftLayoutDirection(true)
            .decoration()
    }
}

private struct OnwardShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.minX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
        return path
    }
}

/// The bar of a page reached from another: an arrow back and the page's name (reference: 51.9 high,
/// the name from x 68).
struct PlainBar<End: View>: View {
    let title: String
    let backSays: String
    let back: () -> Void
    @ViewBuilder var end: End

    var body: some View {
        HStack(spacing: 0) {
            Button(action: back) {
                Icon("icon_back", 24, tint: .white).frame(width: 48, height: 48)
            }
            .buttonStyle(Pressed())
            .padding(.leading, 4)
            .says(backSays)

            Text(title)
                .brand(capped(22), 600)
                .foregroundStyle(.white)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .accessibilityAddTraits(.isHeader)
                .padding(.leading, 16)
                .frame(maxWidth: .infinity, alignment: .leading)
            end
        }
        .frame(height: topBarHeight)
    }
}

extension PlainBar where End == EmptyView {
    init(title: String, backSays: String, back: @escaping () -> Void) {
        self.init(title: title, backSays: backSays, back: back) { EmptyView() }
    }
}

/// A sheet standing on the foot of the screen over a darkened page: a heading, a way out, and lines
/// (reference: heading 20 bold, lines 56 apart with a 24 icon, words from x 63).
struct FootSheet<Content: View>: View {
    @Environment(Place.self) private var place: Place?
    let title: String
    let closeSays: String
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Text(title)
                    .brand(20, 700)
                    .foregroundStyle(.white)
                    .lineLimit(2)
                    .accessibilityAddTraits(.isHeader)
                    .frame(maxWidth: .infinity, alignment: .leading)
                RoundClose(says: closeSays) { place?.close() }
            }
            .padding(.leading, 12)
            .padding(.trailing, 6)
            .padding(.top, 10)
            .padding(.bottom, 6)
            content
        }
        .padding(.bottom, 12)
        .frame(maxWidth: 560)
        .frame(maxWidth: .infinity)
        .background {
            UnevenRoundedRectangle(topLeadingRadius: Corner.card, topTrailingRadius: Corner.card)
                .fill(sheetFill)
                .ignoresSafeArea(edges: .bottom)
        }
        .frame(maxHeight: .infinity, alignment: .bottom)
    }
}

/// One line of a foot sheet.
struct SheetLine: View {
    let icon: String
    let word: String
    var chosen = false
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            HStack(spacing: 27) {
                Group {
                    if icon.isEmpty {
                        CrossShape().stroke(.white, style: StrokeStyle(lineWidth: 1.8, lineCap: .round)).frame(width: 15, height: 15)
                    } else {
                        Icon(icon, 24, tint: .white)
                    }
                }
                .frame(width: 24, height: 24)
                Text(word)
                    .brand(17, chosen ? 700 : 400)
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 56)
        }
        .buttonStyle(Pressed())
        .saysItsWords(on: chosen)
    }
}

/// A page with nothing on it but why, and a way on: not found, no connection, nothing here yet.
struct Problem: View {
    let title: String
    var help: String = ""
    var action: String = ""
    var art: ShelfArt.Subject? = nil
    var go: () -> Void = {}

    var body: some View {
        VStack(spacing: 12) {
            if let art { ShelfArt(art, size: 112).padding(.bottom, 6) }
            Text(title)
                .brand(22, 700)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
                .accessibilityAddTraits(.isHeader)
            if !help.isEmpty {
                Text(help)
                    .brand(16, 400)
                    .foregroundStyle(Muted)
                    .multilineTextAlignment(.center)
            }
            if !action.isEmpty {
                LightButton(word: action, go: go).padding(.top, 8)
            }
        }
        .padding(.horizontal, 32)
        .frame(maxWidth: 480)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// A white button with dark words, as wide as they are.
struct LightButton: View {
    let word: String
    var high: CGFloat = 44
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            Text(word)
                .brand(16, 700)
                .foregroundStyle(Back)
                .lineLimit(1)
                .padding(.horizontal, 24)
                .frame(minHeight: high)
                .background(.white, in: RoundedRectangle(cornerRadius: min(Corner.button, high / 2)))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }
}

/// A grey button with white words, for the second thing to do.
struct QuietButton: View {
    let word: String
    var high: CGFloat = 44
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            Text(word)
                .brand(16, 700)
                .foregroundStyle(.white)
                .lineLimit(1)
                .padding(.horizontal, 18)
                .frame(minHeight: high)
                .background(Color.white.opacity(0.12), in: RoundedRectangle(cornerRadius: min(Corner.button, high / 2)))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }
}

/// What a page is before its rows arrive: names as bars and tiles as flat plates at their final
/// size, still. The reference shows no shimmer and no spinner here.
struct WaitingRows: View {
    var billboard = false
    let says: String

    var body: some View {
        GeometryReader { page in
            VStack(alignment: .leading, spacing: 0) {
                if billboard {
                    RoundedRectangle(cornerRadius: Corner.panel)
                        .fill(Plate)
                        .frame(width: max(0, page.size.width - 2 * cardSide), height: billboardHigh(page.size))
                        .padding(.horizontal, cardSide)
                        .padding(.bottom, 16)
                }
                ForEach(0..<6, id: \.self) { _ in
                    RoundedRectangle(cornerRadius: Corner.card)
                        .fill(Plate)
                        .frame(height: 30.8)
                        .padding(.trailing, 12)
                        .frame(height: 38, alignment: .top)
                    HStack(spacing: 6) {
                        ForEach(0..<Int((page.size.width / (tileWide + 6)).rounded(.up)), id: \.self) { _ in
                            RoundedRectangle(cornerRadius: Corner.card).fill(Plate).frame(width: tileWide, height: tileHigh)
                        }
                    }
                    .padding(.bottom, 12)
                }
                .padding(.leading, 12)
            }
            .frame(width: page.size.width, height: page.size.height, alignment: .topLeading)
            .clipped()
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(says)
        .accessibilityHidden(says.isEmpty)
    }
}

/// Hands the title's own page on this service to another app.
struct ShareTitle<Label: View>: View {
    let server: String
    let title: TitleKey
    let name: String
    let says: String
    @ViewBuilder var label: Label

    var body: some View {
        #if os(tvOS)
        EmptyView()
        #else
        if let address = URL(string: server + titleAddress(title)) {
            ShareLink(item: address, subject: Text(name)) { label }
                .buttonStyle(Pressed())
                .says(says)
        }
        #endif
    }
}
