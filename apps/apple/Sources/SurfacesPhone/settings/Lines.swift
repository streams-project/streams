import Contract
import Ports
import SurfacesShared
import SwiftUI

/// A page inside the settings: its bar, and what it holds, in a column no wider than reads well.
struct StepPage<Content: View, Foot: View>: View {
    let title: String
    let backSays: String
    let back: () -> Void
    @ViewBuilder var content: Content
    @ViewBuilder var foot: Foot

    var body: some View {
        VStack(spacing: 0) {
            PlainBar(title: title, backSays: backSays, back: back)
            ScrollView(.vertical, showsIndicators: false) {
                content
                    .frame(maxWidth: settingsWide, alignment: .leading)
                    .frame(maxWidth: .infinity)
                    .padding(.bottom, 24)
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollDismissesKeyboard(.interactively)
            foot.frame(maxWidth: settingsWide).frame(maxWidth: .infinity)
        }
        .background(Back.ignoresSafeArea())
    }
}

extension StepPage where Foot == EmptyView {
    init(title: String, backSays: String, back: @escaping () -> Void, @ViewBuilder content: () -> Content) {
        self.init(title: title, backSays: backSays, back: back, content: content) { EmptyView() }
    }
}

/// A tablet shows the phone's own column, centred (reference: note 08, the tablet decision).
let settingsWide: CGFloat = 640

/// The pictures at the start of a settings line. Those the brand has no icon for are drawn here.
enum LineMark {
    case icon(String)
    case phone, page, antenna, bin

    @ViewBuilder var view: some View {
        switch self {
        case .icon(let name): Icon(name, 24, tint: .white)
        case .phone: PhoneShape().stroke(.white, style: lineMarkStroke).frame(width: 13, height: 21)
        case .page: PageShape().stroke(.white, style: lineMarkStroke).frame(width: 15, height: 19)
        case .antenna: AntennaShape().stroke(.white, style: lineMarkStroke).frame(width: 22, height: 20)
        case .bin: Bin(size: 22)
        }
    }
}

private let lineMarkStroke = StrokeStyle(lineWidth: 1.7, lineCap: .round, lineJoin: .round)

private struct PhoneShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path(roundedRect: rect, cornerRadius: rect.width * 0.2)
        path.move(to: CGPoint(x: rect.midX - 1.5, y: rect.maxY - 3.5))
        path.addLine(to: CGPoint(x: rect.midX + 1.5, y: rect.maxY - 3.5))
        return path
    }
}

private struct PageShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        let fold = rect.width * 0.36
        path.move(to: CGPoint(x: rect.minX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX - fold, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.minY + fold))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
        path.closeSubpath()
        for at in [0.5, 0.74] {
            path.move(to: CGPoint(x: rect.minX + rect.width * 0.26, y: rect.minY + rect.height * at))
            path.addLine(to: CGPoint(x: rect.maxX - rect.width * 0.26, y: rect.minY + rect.height * at))
        }
        return path
    }
}

/// A mast with waves on both sides (reference: the picture of the network page, 226 wide and 252
/// high with its mast).
struct AntennaShape: Shape {
    var mast = true

    func path(in rect: CGRect) -> Path {
        var path = Path()
        let r = min(rect.width / 2, rect.height * (mast ? 0.42 : 0.5))
        let at = CGPoint(x: rect.midX, y: rect.minY + r * 0.9)
        path.addEllipse(in: CGRect(x: at.x - r * 0.24, y: at.y - r * 0.24, width: r * 0.48, height: r * 0.48))
        for reach in [0.6, 1.0] {
            for side in [0.0, 180.0] {
                let from = Angle.degrees(side - 42), to = Angle.degrees(side + 42)
                path.move(to: CGPoint(x: at.x + r * reach * cos(from.radians), y: at.y + r * reach * sin(from.radians)))
                path.addArc(center: at, radius: r * reach, startAngle: from, endAngle: to, clockwise: false)
            }
        }
        if mast {
            path.move(to: CGPoint(x: at.x, y: at.y + r * 0.24))
            path.addLine(to: CGPoint(x: at.x, y: rect.maxY))
        }
        return path
    }
}

/// How a line stands on its page: in a card of its own (the profile's pages), or edge to edge with
/// a hair of ground between it and the next (the app's pages).
enum LineStand { case card, flat }

/// One line of the settings: a picture, a name, a quieter line under it, and what stands at its end
/// (reference, note 08's captures: pictures of 24 at 30 in a card and 16 edge to edge, names from 66
/// and 56.2, 69.1 high with a line under the name, 90.1 with two, 59.7 edge to edge with none).
struct SetLine<End: View>: View {
    let mark: LineMark?
    let name: String
    var help: String = ""
    var stand: LineStand = .card
    @ViewBuilder var end: End

    var body: some View {
        HStack(spacing: 0) {
            if let mark {
                mark.view
                    .frame(width: 24, height: 24)
                    .padding(.trailing, stand == .card ? 12 : 16)
                    .decoration()
            }
            VStack(alignment: .leading, spacing: 5) {
                if !name.isEmpty {
                    Text(name).brand(16, stand == .card ? 700 : 500).foregroundStyle(.white)
                }
                if !help.isEmpty {
                    Text(help).brand(13, 400).foregroundStyle(quietInk).lineSpacing(3)
                }
            }
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            end.padding(.leading, 12)
        }
        .padding(.horizontal, stand == .card ? 14 : 16)
        .padding(.vertical, 12)
        .frame(minHeight: stand == .card ? 64 : 59.7)
        .background {
            RoundedRectangle(cornerRadius: stand == .card ? Corner.card : 0).fill(Plate)
        }
        .overlay {
            if stand == .card {
                RoundedRectangle(cornerRadius: Corner.card).stroke(Color.white.opacity(0.08), lineWidth: 1)
            }
        }
        .contentShape(Rectangle())
    }
}

/// A line that opens something.
struct OpenLine: View {
    let mark: LineMark?
    let name: String
    var help: String = ""
    var stand: LineStand = .card
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            SetLine(mark: mark, name: name, help: help, stand: stand) { Onward() }
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }
}

/// A line that turns something on and off.
struct SwitchLine: View {
    let mark: LineMark?
    let name: String
    var help: String = ""
    var stand: LineStand = .card
    @Binding var on: Bool

    var body: some View {
        SetLine(mark: mark, name: name, help: help, stand: stand) {
            Toggle("", isOn: $on)
                .labelsHidden()
                .tint(Accent)
                .saysSwitch(name)
        }
    }
}

/// A line chosen from a list, with a ring at its start.
struct ChoiceLine: View {
    let name: String
    var help: String = ""
    let chosen: Bool
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            HStack(spacing: 16) {
                ZStack {
                    Circle().stroke(chosen ? Color.white : quietInk, lineWidth: 2)
                    if chosen { Circle().fill(.white).padding(5) }
                }
                .frame(width: 22, height: 22)
                VStack(alignment: .leading, spacing: 4) {
                    Text(name).brand(16, chosen ? 700 : 500).foregroundStyle(.white)
                    if !help.isEmpty { Text(help).brand(13, 400).foregroundStyle(quietInk) }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
            .frame(minHeight: 56)
        }
        .buttonStyle(Pressed())
        .saysItsWords(on: chosen)
    }
}

/// The name of a group of lines.
struct GroupName: View {
    let word: String
    var inset: Bool = true

    var body: some View {
        Text(word)
            .brand(16, 700)
            .foregroundStyle(.white)
            .accessibilityAddTraits(.isHeader)
            .padding(.horizontal, inset ? 16 : 0)
            .padding(.top, 20)
            .padding(.bottom, 4)
    }
}

/// A button with an edge and no fill, at the foot of a page: the ways out that cannot be undone.
struct EdgedButton: View {
    let word: String
    var danger = false
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            Text(word)
                .brand(16, 700)
                .foregroundStyle(danger ? Join : .white)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .frame(maxWidth: .infinity, minHeight: 48)
                .overlay(RoundedRectangle(cornerRadius: min(Corner.button, 24)).stroke(danger ? Join : Color.white.opacity(0.4), lineWidth: 1))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }
}

/// The one button that finishes a page of typing, as wide as the page, with its work shown in it.
struct FinishButton: View {
    let word: String
    var working = false
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            ZStack {
                Text(word).brand(16, 700).foregroundStyle(Back).opacity(working ? 0 : 1)
                if working { ProgressView().tint(Back) }
            }
            .frame(maxWidth: .infinity, minHeight: 48)
            .background(.white, in: RoundedRectangle(cornerRadius: min(Corner.button, 24)))
        }
        .buttonStyle(Pressed())
        .allowsHitTesting(!working)
        .saysItsWords()
    }
}

/// A line to type in, its name in it until something is typed and small above it after.
struct Typed: View {
    let name: String
    @Binding var text: String
    var hidden = false
    var kind: UITextContentType? = nil
    var keys: UIKeyboardType = .default
    var wrong = false
    var submit: () -> Void = {}
    @FocusState private var here: Bool

    var body: some View {
        let raised = here || !text.isEmpty
        let grow = max(1, BrandFont.asked)
        ZStack(alignment: .leading) {
            Text(name)
                .brand(raised ? 12 : 16, 400)
                .foregroundStyle(quietInk)
                .lineLimit(1)
                .offset(y: raised ? -13 * grow : 0)
                .accessibilityHidden(true)
            Group {
                if hidden { SecureField("", text: $text) } else { TextField("", text: $text) }
            }
            .font(BrandFont.of(16, 400))
            .multilineTextAlignment(.leading)
            .foregroundStyle(.white)
            .tint(.white)
            .textContentType(kind)
            .keyboardType(keys)
            .textInputAutocapitalization(kind == .name ? .words : .never)
            .autocorrectionDisabled()
            .focused($here)
            .onSubmit(submit)
            .accessibilityLabel(name)
            .offset(y: raised ? 7 * grow : 0)
        }
        .padding(.horizontal, 16)
        .frame(height: grown(56, lines: raised ? 1.7 : 1))
        .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: Corner.field))
        .overlay(RoundedRectangle(cornerRadius: Corner.field).stroke(wrong ? Join : here ? .white : Color.white.opacity(0.35), lineWidth: here || wrong ? 2 : 1))
        .contentShape(Rectangle())
        .onTapGesture { here = true }
        .animation(.easeOut(duration: 0.15), value: raised)
    }
}

/// Why something typed was not taken.
struct Wrong: View {
    let word: String?

    var body: some View {
        if let word, !word.isEmpty {
            Text(word)
                .brand(14, 500)
                .foregroundStyle(Join)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
