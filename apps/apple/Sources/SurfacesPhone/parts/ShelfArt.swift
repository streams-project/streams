import SurfacesShared
import SwiftUI

/// Our own small pictures for a shelf with nothing on it and for the head of a page: a chest with a
/// title rising out of it, a clock, a thumb, a controller, a bell, a glass, a flame, a calendar.
/// Drawn here from the brand's two colours, their mixes, white and the ground, so a new brand.json
/// repaints them, and sharp at every size from a pill's 22 to a page's 120.
struct ShelfArt: View {
    enum Subject: CaseIterable { case chest, clock, thumb, games, bell, glass, flame, calendar, spark }

    let subject: Subject
    var size: CGFloat = 54

    init(_ subject: Subject, size: CGFloat = 54) {
        self.subject = subject
        self.size = size
    }

    var body: some View {
        Canvas { context, room in
            context.scaleBy(x: room.width / 100, y: room.height / 100)
            // Under 30 points the light around a thing only muddies it.
            if size >= 30 { glow(&context) }
            switch subject {
            case .chest: chest(&context)
            case .clock: clock(&context)
            case .thumb: thumb(&context)
            case .games: games(&context)
            case .bell: bell(&context)
            case .glass: glass(&context)
            case .flame: flame(&context)
            case .calendar: calendar(&context)
            case .spark: spark(&context)
            }
        }
        .frame(width: size, height: size)
        // A picture does not turn round with the page: a clock and a thumb read the same in Arabic.
        .environment(\.layoutDirection, .leftToRight)
        .decoration()
    }
}

/// A colour part of the way from one brand colour to another.
func mix(_ from: Color, _ to: Color, _ part: CGFloat) -> Color {
    var a = (CGFloat(0), CGFloat(0), CGFloat(0), CGFloat(0)), b = a
    UIColor(from).getRed(&a.0, green: &a.1, blue: &a.2, alpha: &a.3)
    UIColor(to).getRed(&b.0, green: &b.1, blue: &b.2, alpha: &b.3)
    return Color(red: a.0 + (b.0 - a.0) * part, green: a.1 + (b.1 - a.1) * part, blue: a.2 + (b.2 - a.2) * part)
}

/// A colour part of the way round from one brand colour to another by the short way of the colour
/// wheel. Blue and red mixed straight are a dull mauve; this way they pass through violet and pink.
private func turn(_ from: Color, _ to: Color, _ part: CGFloat) -> Color {
    var a = (CGFloat(0), CGFloat(0), CGFloat(0), CGFloat(0)), b = a
    UIColor(from).getHue(&a.0, saturation: &a.1, brightness: &a.2, alpha: &a.3)
    UIColor(to).getHue(&b.0, saturation: &b.1, brightness: &b.2, alpha: &b.3)
    var round = b.0 - a.0
    if round > 0.5 { round -= 1 } else if round < -0.5 { round += 1 }
    let hue = a.0 + round * part
    return Color(hue: hue - hue.rounded(.down), saturation: a.1 + (b.1 - a.1) * part, brightness: a.2 + (b.2 - a.2) * part)
}

private let cool = Accent
private let warm = mix(turn(Accent, Join, 0.8), Join, 0.25)
private let hot = mix(Join, .white, 0.12)
private let pale = mix(Accent, .white, 0.55)
private let blush = mix(turn(Accent, Join, 0.42), .white, 0.18)
private let deep = mix(Accent, Back, 0.55)
private let dusk = mix(turn(Accent, Join, 0.7), Back, 0.6)

private func at(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x, y: y) }

/// Light from the top left to the foot, the same on every picture so they read as one set.
private func fall(_ colours: [Color], _ box: CGRect) -> GraphicsContext.Shading {
    .linearGradient(Gradient(colors: colours), startPoint: at(box.minX, box.minY), endPoint: at(box.maxX * 0.7 + box.minX * 0.3, box.maxY))
}

private func block(_ x: CGFloat, _ y: CGFloat, _ wide: CGFloat, _ high: CGFloat, _ round: CGFloat) -> Path {
    Path(roundedRect: CGRect(x: x, y: y, width: wide, height: high), cornerRadius: round, style: .continuous)
}

private func star(_ context: inout GraphicsContext, _ x: CGFloat, _ y: CGFloat, _ far: CGFloat, _ strength: CGFloat = 1) {
    var path = Path()
    path.move(to: at(x, y - far))
    path.addQuadCurve(to: at(x + far, y), control: at(x, y))
    path.addQuadCurve(to: at(x, y + far), control: at(x, y))
    path.addQuadCurve(to: at(x - far, y), control: at(x, y))
    path.addQuadCurve(to: at(x, y - far), control: at(x, y))
    context.fill(path, with: .color(.white.opacity(strength)))
}

private func triangle(_ x: CGFloat, _ y: CGFloat, _ high: CGFloat) -> Path {
    var path = Path()
    path.move(to: at(x - high * 0.38, y - high / 2))
    path.addLine(to: at(x + high * 0.52, y))
    path.addLine(to: at(x - high * 0.38, y + high / 2))
    path.closeSubpath()
    return path
}

private func line(_ wide: CGFloat) -> StrokeStyle { StrokeStyle(lineWidth: wide, lineCap: .round, lineJoin: .round) }

private func glow(_ context: inout GraphicsContext) {
    context.fill(
        Path(ellipseIn: CGRect(x: -6, y: -6, width: 112, height: 112)),
        with: .radialGradient(
            Gradient(colors: [warm.opacity(0.42), cool.opacity(0.16), cool.opacity(0)]),
            center: at(50, 48), startRadius: 4, endRadius: 56
        )
    )
}

// The lid stands open, light comes up out of the box, and a title rises in it.
private func chest(_ context: inout GraphicsContext) {
    var lid = Path()
    lid.move(to: at(18, 40))
    lid.addLine(to: at(23, 20))
    lid.addQuadCurve(to: at(32, 12), control: at(25, 12))
    lid.addLine(to: at(68, 12))
    lid.addQuadCurve(to: at(77, 20), control: at(75, 12))
    lid.addLine(to: at(82, 40))
    lid.closeSubpath()
    context.fill(lid, with: fall([blush, warm, dusk], lid.boundingRect))
    var hollow = Path()
    hollow.move(to: at(25, 40))
    hollow.addLine(to: at(29, 23))
    hollow.addQuadCurve(to: at(34, 19), control: at(30, 19))
    hollow.addLine(to: at(66, 19))
    hollow.addQuadCurve(to: at(71, 23), control: at(70, 19))
    hollow.addLine(to: at(75, 40))
    hollow.closeSubpath()
    context.fill(hollow, with: .linearGradient(Gradient(colors: [dusk, mix(dusk, blush, 0.6)]), startPoint: at(50, 19), endPoint: at(50, 42)))

    var beam = Path()
    beam.move(to: at(24, 46))
    beam.addLine(to: at(10, 6))
    beam.addLine(to: at(90, 6))
    beam.addLine(to: at(76, 46))
    beam.closeSubpath()
    context.drawLayer { light in
        light.blendMode = .plusLighter
        light.fill(beam, with: .linearGradient(Gradient(colors: [blush.opacity(0), blush.opacity(0.42)]), startPoint: at(50, 4), endPoint: at(50, 46)))
    }

    context.drawLayer { card in
        card.translateBy(x: 50, y: 31)
        card.rotate(by: .degrees(-9))
        card.fill(block(-14, -13, 28, 26, 4), with: .linearGradient(Gradient(colors: [.white, pale]), startPoint: at(-14, -13), endPoint: at(14, 13)))
        card.fill(triangle(1, 0, 12), with: .color(mix(warm, Back, 0.2)))
    }

    let front = block(13, 42, 74, 46, 7)
    context.fill(front, with: fall([mix(cool, .white, 0.22), cool, deep], front.boundingRect))
    var head = context
    head.clip(to: front)
    head.fill(block(13, 42, 74, 7, 1), with: .color(.white.opacity(0.30)))
    for x in [CGFloat(23), 70] {
        context.fill(block(x, 42, 7, 46, 1), with: .color(.white.opacity(0.20)))
    }
    let lock = block(41, 50, 18, 20, 5)
    context.fill(lock, with: .linearGradient(Gradient(colors: [.white, pale]), startPoint: at(41, 50), endPoint: at(59, 70)))
    context.fill(Path(ellipseIn: CGRect(x: 47, y: 55, width: 6, height: 6)), with: .color(deep))
    context.fill(block(48.6, 58, 2.8, 7, 1.4), with: .color(deep))
    context.stroke(front, with: .color(.white.opacity(0.22)), lineWidth: 1)
    star(&context, 83, 18, 7)
    star(&context, 14, 27, 5, 0.85)
    star(&context, 70, 6, 3.5, 0.7)
}

// A clock whose hand has part of the round behind it: where the viewer left off.
private func clock(_ context: inout GraphicsContext) {
    let face = Path(ellipseIn: CGRect(x: 14, y: 14, width: 72, height: 72))
    context.fill(face, with: fall([blush, warm, dusk], face.boundingRect))
    let inner = Path(ellipseIn: CGRect(x: 22, y: 22, width: 56, height: 56))
    context.fill(inner, with: fall([mix(cool, .white, 0.12), cool, deep], inner.boundingRect))
    var ring = Path()
    ring.addArc(center: at(50, 50), radius: 32, startAngle: .degrees(-90), endAngle: .degrees(130), clockwise: false)
    context.stroke(ring, with: .color(.white.opacity(0.9)), style: line(4))
    context.fill(triangle(52, 50, 24), with: .color(.white))
    star(&context, 84, 20, 7)
    star(&context, 16, 80, 4.5, 0.8)
}

private func thumb(_ context: inout GraphicsContext) {
    let cuff = block(13, 45, 17, 38, 5)
    context.fill(cuff, with: fall([mix(cool, .white, 0.25), cool, deep], cuff.boundingRect))
    var hand = Path()
    hand.move(to: at(35, 47))
    hand.addCurve(to: at(48, 14), control1: at(45, 39), control2: at(47, 28))
    hand.addCurve(to: at(61, 26), control1: at(56, 12), control2: at(62, 18))
    hand.addCurve(to: at(57, 42), control1: at(61, 32), control2: at(59, 37))
    hand.addLine(to: at(78, 42))
    hand.addCurve(to: at(87, 53), control1: at(85, 42), control2: at(89, 47))
    hand.addLine(to: at(80, 76))
    hand.addCurve(to: at(69, 84), control1: at(78, 82), control2: at(74, 84))
    hand.addLine(to: at(46, 84))
    hand.addCurve(to: at(35, 79), control1: at(41, 84), control2: at(38, 82))
    hand.closeSubpath()
    context.fill(hand, with: fall([blush, warm, dusk], hand.boundingRect))
    for y in [CGFloat(54), 64, 74] {
        var fold = Path()
        fold.move(to: at(67, y))
        fold.addLine(to: at(80 - (y - 54) * 0.25, y))
        context.stroke(fold, with: .color(.white.opacity(0.35)), style: line(2.4))
    }
    context.stroke(hand, with: .color(.white.opacity(0.22)), lineWidth: 1)
    star(&context, 80, 22, 8)
    star(&context, 28, 28, 5, 0.85)
}

private func games(_ context: inout GraphicsContext) {
    var pad = Path()
    pad.move(to: at(30, 30))
    pad.addLine(to: at(70, 30))
    pad.addCurve(to: at(92, 62), control1: at(84, 30), control2: at(89, 46))
    pad.addCurve(to: at(74, 76), control1: at(95, 80), control2: at(83, 85))
    pad.addLine(to: at(65, 66))
    pad.addLine(to: at(35, 66))
    pad.addLine(to: at(26, 76))
    pad.addCurve(to: at(8, 62), control1: at(17, 85), control2: at(5, 80))
    pad.addCurve(to: at(30, 30), control1: at(11, 46), control2: at(16, 30))
    pad.closeSubpath()
    context.fill(pad, with: fall([mix(cool, .white, 0.25), cool, warm], pad.boundingRect))
    context.stroke(pad, with: .color(.white.opacity(0.25)), lineWidth: 1)
    context.fill(block(27.5, 38, 6, 20, 2.5), with: .color(.white))
    context.fill(block(20.5, 45, 20, 6, 2.5), with: .color(.white))
    for (x, y, ink) in [(CGFloat(70), CGFloat(41), blush), (77, 48, Color.white), (63, 48, .white), (70, 55, blush)] {
        context.fill(Path(ellipseIn: CGRect(x: x - 3.6, y: y - 3.6, width: 7.2, height: 7.2)), with: .color(ink))
    }
    star(&context, 84, 18, 7)
    star(&context, 18, 22, 4.5, 0.8)
}

private func bell(_ context: inout GraphicsContext) {
    context.fill(Path(ellipseIn: CGRect(x: 40, y: 72, width: 20, height: 18)), with: fall([blush, warm, dusk], CGRect(x: 40, y: 72, width: 20, height: 18)))
    var body = Path()
    body.move(to: at(50, 12))
    body.addCurve(to: at(75, 40), control1: at(66, 13), control2: at(75, 24))
    body.addCurve(to: at(84, 72), control1: at(75, 58), control2: at(80, 64))
    body.addQuadCurve(to: at(80, 78), control: at(86, 78))
    body.addLine(to: at(20, 78))
    body.addQuadCurve(to: at(16, 72), control: at(14, 78))
    body.addCurve(to: at(25, 40), control1: at(20, 64), control2: at(25, 58))
    body.addCurve(to: at(50, 12), control1: at(25, 24), control2: at(34, 13))
    context.fill(body, with: fall([mix(cool, .white, 0.28), cool, deep], body.boundingRect))
    var shine = Path()
    shine.move(to: at(34, 52))
    shine.addCurve(to: at(45, 22), control1: at(34, 38), control2: at(36, 27))
    context.stroke(shine, with: .color(.white.opacity(0.55)), style: line(4))
    star(&context, 82, 22, 8)
    star(&context, 14, 34, 4.5, 0.8)
}

private func glass(_ context: inout GraphicsContext) {
    var handle = Path()
    handle.move(to: at(65, 65))
    handle.addLine(to: at(84, 84))
    context.stroke(handle, with: fall([blush, warm, dusk], CGRect(x: 62, y: 62, width: 26, height: 26)), style: line(13))
    let rim = Path(ellipseIn: CGRect(x: 14, y: 14, width: 58, height: 58))
    context.fill(rim, with: fall([mix(cool, .white, 0.35), cool, deep], rim.boundingRect))
    let lens = Path(ellipseIn: CGRect(x: 22, y: 22, width: 42, height: 42))
    context.fill(lens, with: .color(Back.opacity(0.72)))
    context.fill(triangle(44, 43, 18), with: .color(.white))
    star(&context, 80, 24, 7)
}

private func flame(_ context: inout GraphicsContext) {
    var outer = Path()
    outer.move(to: at(52, 8))
    outer.addCurve(to: at(82, 60), control1: at(56, 28), control2: at(82, 36))
    outer.addCurve(to: at(50, 92), control1: at(82, 80), control2: at(68, 92))
    outer.addCurve(to: at(18, 60), control1: at(32, 92), control2: at(18, 80))
    outer.addCurve(to: at(32, 34), control1: at(18, 48), control2: at(24, 40))
    outer.addCurve(to: at(40, 46), control1: at(32, 42), control2: at(36, 46))
    outer.addCurve(to: at(52, 8), control1: at(48, 38), control2: at(46, 20))
    context.fill(outer, with: fall([hot, turn(Join, Accent, 0.2), warm], outer.boundingRect))
    var inner = Path()
    inner.move(to: at(52, 48))
    inner.addCurve(to: at(66, 72), control1: at(54, 57), control2: at(66, 60))
    inner.addCurve(to: at(50, 86), control1: at(66, 81), control2: at(59, 86))
    inner.addCurve(to: at(34, 72), control1: at(41, 86), control2: at(34, 81))
    inner.addCurve(to: at(52, 48), control1: at(34, 62), control2: at(49, 60))
    context.fill(inner, with: .linearGradient(Gradient(colors: [.white, mix(warm, .white, 0.45)]), startPoint: at(50, 48), endPoint: at(50, 88)))
}

private func calendar(_ context: inout GraphicsContext) {
    let page = block(14, 20, 72, 68, 11)
    context.fill(page, with: fall([.white, pale], page.boundingRect))
    var head = context
    head.clip(to: page)
    head.fill(Path(CGRect(x: 14, y: 20, width: 72, height: 20)), with: fall([blush, warm], CGRect(x: 14, y: 20, width: 72, height: 20)))
    for x in [CGFloat(30), 64] { context.fill(block(x, 11, 7, 18, 3.5), with: .color(mix(cool, .white, 0.2))) }
    context.fill(triangle(51, 64, 28), with: .color(cool))
}

private func spark(_ context: inout GraphicsContext) {
    var path = Path()
    path.move(to: at(44, 10))
    path.addQuadCurve(to: at(80, 54), control: at(48, 50))
    path.addQuadCurve(to: at(44, 94), control: at(48, 58))
    path.addQuadCurve(to: at(8, 54), control: at(40, 58))
    path.addQuadCurve(to: at(44, 10), control: at(40, 50))
    context.fill(path, with: fall([mix(cool, .white, 0.4), cool, warm], path.boundingRect))
    var small = Path()
    small.move(to: at(78, 6))
    small.addQuadCurve(to: at(94, 24), control: at(79, 23))
    small.addQuadCurve(to: at(78, 42), control: at(79, 25))
    small.addQuadCurve(to: at(62, 24), control: at(77, 25))
    small.addQuadCurve(to: at(78, 6), control: at(77, 23))
    context.fill(small, with: .color(blush))
}

/// A shelf with nothing on it yet: our picture, what the shelf is, how it fills, and a way to start
/// (reference: a card 12 in from each side, the picture 54, words from 86, a pill 44 high).
struct EmptyShelf: View {
    let art: ShelfArt.Subject
    let title: String
    var help: String = ""
    var action: String = ""
    var go: () -> Void = {}

    var body: some View {
        HStack(alignment: help.isEmpty && action.isEmpty ? .center : .top, spacing: 14) {
            ShelfArt(art).padding(.leading, 18)
            VStack(alignment: .leading, spacing: 5) {
                Text(title).brand(18, 700).foregroundStyle(.white).accessibilityAddTraits(.isHeader)
                if !help.isEmpty {
                    Text(help).brand(16, 400).foregroundStyle(quietInk).fixedSize(horizontal: false, vertical: true)
                }
                if !action.isEmpty {
                    Button(action: go) {
                        Text(action)
                            .brand(16, 700)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 17)
                            .frame(minHeight: 43)
                            .background(Color.white.opacity(0.2), in: RoundedRectangle(cornerRadius: min(Corner.button, 21.5)))
                    }
                    .buttonStyle(Pressed())
                    .saysItsWords()
                    .padding(.top, 9)
                }
            }
            .multilineTextAlignment(.leading)
            Spacer(minLength: 12)
        }
        .padding(.vertical, 16)
        .frame(minHeight: 90)
        .background(Plate, in: RoundedRectangle(cornerRadius: Corner.card))
        .overlay(RoundedRectangle(cornerRadius: Corner.card).strokeBorder(hairline, lineWidth: 1))
        .padding(.horizontal, 12)
        .padding(.bottom, 16)
    }
}
