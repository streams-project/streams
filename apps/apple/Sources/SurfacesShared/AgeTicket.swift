import Contract
import SwiftUI

/// The eight colours of a maturity ticket, each a fill and the ink that reads on it at 4.5 to 1 or
/// better (`MacTests` measures every pair). They are the mark's own and not the brand's: a green
/// ticket means the same thing in every app this is built into, so none of them is in `brand.json`.
public enum AgeInk: CaseIterable, Sendable {
    case green, yellow, orange, pink, red, darkRed, blue, grey

    /// The ticket's colour, 0xRRGGBB.
    public var fill: UInt32 {
        switch self {
        case .green: 0x00A826
        case .yellow: 0xF5A800
        case .orange: 0xF05A1A
        case .pink: 0xEB287F
        case .red: 0xDC1420
        case .darkRed: 0x7F1D1D
        case .blue: 0x0060CF
        case .grey: 0x6B6B72
        }
    }

    /// The label's colour on it, 0xRRGGBB.
    public var ink: UInt32 {
        switch self {
        case .green, .yellow, .orange, .pink: 0x0B0B0C
        case .red, .darkRed, .blue, .grey: 0xFFFFFF
        }
    }

    /// The colours of a title's mark. The server picks the tone, because it knows which system the
    /// viewer reads and which certificates the title holds (`server/crates/server-rules/src/age.rs`),
    /// so a tone that arrives is painted and never worked out again. Only a tone newer than this
    /// build, or none at all, falls back on the label.
    public static func of(_ mark: AgeMark) -> AgeInk {
        switch mark.tone {
        case .green: .green
        case .yellow: .yellow
        case .orange: .orange
        case .pink: .pink
        case .red: .red
        case .darkRed: .darkRed
        case .blue: .blue
        case .grey: .grey
        default: ofLabel(mark.label)
        }
    }

    /// The colours of a published label that came without a tone. Anything not on the list is grey,
    /// which is what "not rated" wears: nothing is guessed.
    public static func ofLabel(_ label: String) -> AgeInk {
        switch label.trimmingCharacters(in: .whitespacesAndNewlines).uppercased() {
        case "U", "G", "TV-Y", "TV-G", "ALL": .green
        case "PG", "TV-PG", "TV-Y7", "TV-Y7-FV", "8+": .yellow
        case "12", "12A", "PG-13", "TV-14", "12+": .orange
        case "15", "15+": .pink
        case "18", "R", "TV-MA", "16+", "18+": .red
        case "NC-17": .darkRed
        case "R18": .blue
        default: .grey
        }
    }
}

/// A ticket's outline: a crisp rectangle with a half round notch cut out of each short side, so
/// whatever is behind it shows through.
public struct TicketShape: Shape {
    public let notch: CGFloat
    public let corner: CGFloat

    public init(notch: CGFloat, corner: CGFloat = AgeTicket.corner) {
        self.notch = notch
        self.corner = corner
    }

    public func path(in rect: CGRect) -> Path {
        let middle = rect.midY
        var path = Path()
        path.move(to: CGPoint(x: rect.minX + corner, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX - corner, y: rect.minY))
        path.addArc(center: CGPoint(x: rect.maxX - corner, y: rect.minY + corner), radius: corner, startAngle: .degrees(-90), endAngle: .degrees(0), clockwise: false)
        if notch > 0 {
            path.addLine(to: CGPoint(x: rect.maxX, y: middle - notch))
            // Turned against the outline, so the arc goes into the ticket and not out of it.
            path.addArc(center: CGPoint(x: rect.maxX, y: middle), radius: notch, startAngle: .degrees(-90), endAngle: .degrees(90), clockwise: true)
        }
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY - corner))
        path.addArc(center: CGPoint(x: rect.maxX - corner, y: rect.maxY - corner), radius: corner, startAngle: .degrees(0), endAngle: .degrees(90), clockwise: false)
        path.addLine(to: CGPoint(x: rect.minX + corner, y: rect.maxY))
        path.addArc(center: CGPoint(x: rect.minX + corner, y: rect.maxY - corner), radius: corner, startAngle: .degrees(90), endAngle: .degrees(180), clockwise: false)
        if notch > 0 {
            path.addLine(to: CGPoint(x: rect.minX, y: middle + notch))
            path.addArc(center: CGPoint(x: rect.minX, y: middle), radius: notch, startAngle: .degrees(90), endAngle: .degrees(-90), clockwise: true)
        }
        path.addLine(to: CGPoint(x: rect.minX, y: rect.minY + corner))
        path.addArc(center: CGPoint(x: rect.minX + corner, y: rect.minY + corner), radius: corner, startAngle: .degrees(180), endAngle: .degrees(270), clockwise: false)
        path.closeSubpath()
        return path
    }
}

/// The maturity ticket: a title's age mark drawn as a cinema ticket.
///
/// Its measurements are shares of its type size, so one shape serves every place a mark is drawn.
/// Its words run left to right on every page and keep Western digits: a label is a certificate and
/// not a sentence, so `12+` keeps its sign on the right where the page runs the other way.
public struct AgeTicket: SwiftUI.View {
    /// A ticket's height, its least width, the room beside its label and a notch, in ems.
    public static let high: CGFloat = 1.7
    public static let leastWide: CGFloat = 2.4
    public static let beside: CGFloat = 0.85
    public static let notch: CGFloat = 0.28
    /// The mark's own corner, in points: crisp, and not one of `brand.json`'s.
    public static let corner: CGFloat = 2
    /// The type size under which a notch cannot be read and is left out.
    public static let notchFrom: CGFloat = 12

    public static func notchOf(_ em: CGFloat) -> CGFloat {
        em < notchFrom ? 0 : em * notch
    }

    let label: String
    let colours: AgeInk
    let size: CGFloat

    public init(_ mark: AgeMark, size: CGFloat = 13) {
        label = mark.label
        colours = AgeInk.of(mark)
        self.size = size
    }

    public var body: some SwiftUI.View {
        let em = size * BrandFont.scale
        let shape = TicketShape(notch: Self.notchOf(em))
        Text(label)
            .brand(size, 800)
            .tracking(em * 0.01)
            .monospacedDigit()
            .foregroundStyle(paint(colours.ink))
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, em * Self.beside)
            .frame(minWidth: em * Self.leastWide)
            .frame(height: em * Self.high)
            .background {
                // The rim first: the fill covers the inner half of the line and leaves the outer one.
                shape.stroke(Color.black.opacity(0.55), lineWidth: 1)
                shape.fill(paint(colours.fill))
            }
            .environment(\.layoutDirection, .leftToRight)
    }

    private func paint(_ rgb: UInt32) -> Color {
        Color(
            red: Double((rgb >> 16) & 0xFF) / 255.0,
            green: Double((rgb >> 8) & 0xFF) / 255.0,
            blue: Double(rgb & 0xFF) / 255.0
        )
    }
}
