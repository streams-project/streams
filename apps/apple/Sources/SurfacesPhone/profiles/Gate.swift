import Contract
import CoreImage
import Ports
import SurfacesShared
import SwiftUI
import UIKit

extension Profile: Identifiable {}

// MARK: - Safe Collection Access

private extension Collection {
    subscript(safe index: Index) -> Element? {
        indices.contains(index) ? self[index] : nil
    }
}

// MARK: - Arc Sheet Shape

/// The circular arc top edge of the chooser sheet: apex at 685.6 pt, sag of 15.2 pt at both edges,
/// and radius ~1465 pt, measured from the Pixel 8 and iPhone reference frames.
public struct ArcSheetShape: Shape {
    public var apexY: CGFloat
    public var radius: CGFloat
    public var sag: CGFloat

    public init(apexY: CGFloat = 685.6, radius: CGFloat = 1465.0, sag: CGFloat = 15.2) {
        self.apexY = apexY
        self.radius = radius
        self.sag = sag
    }

    public func path(in rect: CGRect) -> Path {
        var path = Path()
        let w = rect.width
        let h = rect.height
        let halfW = w / 2.0

        let r = radius > 0 ? radius : (halfW * halfW + sag * sag) / (2.0 * sag)
        let clampedHalfW = min(halfW, r)
        let theta = asin(Double(clampedHalfW / r))
        let centerY = apexY + r

        path.addArc(
            center: CGPoint(x: halfW, y: centerY),
            radius: r,
            startAngle: .radians(.pi * 1.5 - theta),
            endAngle: .radians(.pi * 1.5 + theta),
            clockwise: false
        )
        path.addLine(to: CGPoint(x: w, y: h))
        path.addLine(to: CGPoint(x: 0, y: h))
        path.closeSubpath()
        return path
    }
}

// MARK: - Tint Model

/// The extracted hue and saturation from a title's art, applying the measured brightness model.
struct GateTint: Equatable {
    var h: CGFloat
    var s: CGFloat

    static let neutral = GateTint(h: 0.0, s: 0.0)

    /// Bottom fade target and strip between art and arc: HSV(h, s, 0.13).
    var bandColor: Color {
        Color(hue: Double(h), saturation: Double(s), brightness: 0.13)
    }

    /// Sheet gradient: V starts at 0.13 from apex down to y 702.4 pt, then rises linearly to 0.40 at bottom.
    func sheetGradient(apexY: CGFloat, sheetHeight: CGFloat) -> some View {
        let stopLocation: CGFloat = sheetHeight > 0 ? min(max((702.4 - apexY) / sheetHeight, 0.04), 0.25) : 0.08
        return LinearGradient(
            stops: [
                .init(color: Color(hue: Double(h), saturation: Double(s), brightness: 0.13), location: 0),
                .init(color: Color(hue: Double(h), saturation: Double(s), brightness: 0.13), location: stopLocation),
                .init(color: Color(hue: Double(h), saturation: Double(s), brightness: 0.40), location: 1.0)
            ],
            startPoint: .top,
            endPoint: .bottom
        )
    }

    /// Edit tile: HSV(h, s, 0.44) with 20% white overlay.
    var editTileColor: Color {
        Color(hue: Double(h), saturation: Double(s), brightness: 0.44)
    }
}

/// CoreImage average color extraction in HSV color space.
private func extractTintFromImage(_ image: UIImage) -> GateTint? {
    guard let ciImage = CIImage(image: image) else { return nil }
    let extent = ciImage.extent
    let lowerHalf = CGRect(
        x: extent.origin.x,
        y: extent.origin.y,
        width: extent.width,
        height: extent.height / 2.0
    )
    guard let filter = CIFilter(name: "CIAreaAverage", parameters: [
        kCIInputImageKey: ciImage,
        kCIInputExtentKey: CIVector(cgRect: lowerHalf)
    ]), let output = filter.outputImage else { return nil }

    var bitmap = [UInt8](repeating: 0, count: 4)
    let context = CIContext(options: [.workingColorSpace: NSNull()])
    context.render(
        output,
        toBitmap: &bitmap,
        rowBytes: 4,
        bounds: CGRect(x: 0, y: 0, width: 1, height: 1),
        format: .RGBA8,
        colorSpace: nil
    )

    let r = CGFloat(bitmap[0]) / 255.0
    let g = CGFloat(bitmap[1]) / 255.0
    let b = CGFloat(bitmap[2]) / 255.0

    var h: CGFloat = 0
    var s: CGFloat = 0
    var v: CGFloat = 0
    var a: CGFloat = 0
    UIColor(red: r, green: g, blue: b, alpha: 1.0).getHue(&h, saturation: &s, brightness: &v, alpha: &a)
    return GateTint(h: h, s: max(s, 0.20))
}

// MARK: - Date Formatting Helper

private func formatGateDate(_ dateStr: String?, _ lang: String) -> String {
    guard let dateStr, !dateStr.isEmpty else { return "" }
    let parser = DateFormatter()
    parser.dateFormat = "yyyy-MM-dd"
    parser.timeZone = TimeZone(secondsFromGMT: 0)
    guard let date = parser.date(from: dateStr) else { return dateStr }

    let formatter = DateFormatter()
    formatter.locale = Locale(identifier: lang)
    formatter.setLocalizedDateFormatFromTemplate("dMMMM")
    let formatted = formatter.string(from: date)
    return number(formatted)
}

// MARK: - Gate View

/// From a face to its name: 14.8 to the top of the letters, which stand 3.4 down in their line.
private let nameGap: CGFloat = 11.4

/// The Apple twin of the Phone Gate Chooser. Displays background art carousel with Ken
/// Burns zoom, title logo, localized gate lines, arc sheet with dynamic tint model,
/// 3-column profile grid with Kids badge and lock icons, manage mode, and PIN entry sheet.
public struct GateView: View {
    public let shell: Shell
    public let seen: Seen

    @State private var gate: ProfileGate?
    @State private var currentIndex: Int = 0
    @State private var isManaging: Bool = false
    /// The pages opened over the chooser: a profile to change, and what that page opens.
    @State private var steps: [SettingsStep] = []
    @State private var held = Held()
    @Environment(Place.self) private var place: Place?
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var zoomScale: CGFloat = 1.0
    @State private var tintState: GateTint = .neutral
    @State private var carouselTask: Task<Void, Never>?

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        GeometryReader { geo in
            let totalW = geo.size.width
            let totalH = geo.size.height
            let topInset = geo.safeAreaInsets.top
            let bottomInset = geo.safeAreaInsets.bottom

            let wc = widthClass(totalW)
            let isTablet = wc != .compact
            // Measured from the top of the glass on the reference, 669.7 of 936.6, and higher on a
            // shorter phone, so two rows and their names stay over the system's own bar.
            let defaultRow1Top: CGFloat = isTablet ? totalH * 0.56 : 669.7 - topInset
            let maxRow1Top = max(340.0 - topInset, totalH - 241.4)
            let row1Top = min(defaultRow1Top, maxRow1Top)
            let sheetApex = row1Top + 15.9
            let blockBottom = row1Top - 65.2
            let artHeight = row1Top

            ZStack(alignment: .top) {
                // Background base color
                Back.ignoresSafeArea()
                // The strip between the art's foot and the arc is the band's colour, not the page's.
                tintState.bandColor.ignoresSafeArea()

                // Background Art & Fade (extends under the status bar to the top edge)
                artArea(width: totalW, height: artHeight + topInset)
                    .offset(y: -topInset)

                // Title Logo and Line Block
                titleBlock(width: totalW, blockBottom: blockBottom)

                // Profiles Choose / Manage Label
                labelBlock(width: totalW, row1Top: row1Top)

                // Arc Sheet Background (extends under the bottom safe area to the foot)
                arcSheet(width: totalW, height: totalH + bottomInset, apexY: sheetApex)

                // Profile Grid
                profileGrid(width: totalW, row1Top: row1Top, widthClass: wc)
            }
            .frame(width: totalW, height: totalH, alignment: .top)
            .unread(!steps.isEmpty)
            .overlay {
                ZStack {
                    ForEach(Array(steps.enumerated()), id: \.offset) { at, step in
                        StepView(shell: shell, seen: seen, held: held, step: step, open: open) {
                            withAnimation(.easeOut(duration: 0.22)) { _ = steps.popLast() }
                        }
                        .id(step)
                        .unread(at < steps.count - 1)
                        .transition(comes(from: .trailing, still))
                        .zIndex(Double(at))
                    }
                }
            }
        }
        .task {
            await loadGateData()
            startCarousel()
        }
        .onDisappear {
            carouselTask?.cancel()
        }
    }

    private func open(_ step: SettingsStep) {
        withAnimation(.easeOut(duration: 0.25)) { steps.append(step) }
    }

    // MARK: - Art Area

    @ViewBuilder
    private func artArea(width: CGFloat, height: CGFloat) -> some View {
        let activeTitle = gate?.titles[safe: currentIndex]
        let artUrl = activeTitle.flatMap { gateArtUrl($0.tile) }

        ZStack {
            // Band color background
            tintState.bandColor
                .frame(width: width, height: height)

            if let artUrl {
                // The art fills the page, so its box is the page's: measured here, where the
                // geometry is, rather than guessed. `updateTint` reads the same address in a box of
                // its own and that is on purpose - see there.
                Art(shell.pictures, artUrl, box: CGSize(width: width, height: height))
                    .scaleEffect(zoomScale, anchor: UnitPoint(x: 0.5, y: 0.51))
                    .frame(width: width, height: height)
                    .clipped()
                    .transition(.opacity)
                    .id(artUrl)

                // Vertical gradient fading to band colour: full strength to ~0.67, fading to 0.96
                LinearGradient(
                    stops: [
                        .init(color: .clear, location: 0.0),
                        .init(color: .clear, location: 0.67),
                        .init(color: tintState.bandColor.opacity(0.85), location: 0.88),
                        .init(color: tintState.bandColor, location: 0.98),
                        .init(color: tintState.bandColor, location: 1.0)
                    ],
                    startPoint: .top,
                    endPoint: .bottom
                )
                .frame(width: width, height: height)
            }
        }
        .frame(width: width, height: height)
        .clipped()
    }

    // MARK: - Title Block (Logo & Line)

    @ViewBuilder
    private func titleBlock(width: CGFloat, blockBottom: CGFloat) -> some View {
        let activeTitle = gate?.titles[safe: currentIndex]
        let logoUrl = activeTitle.flatMap { gateLogoUrl($0.tile) }
        let lineText = activeTitle.flatMap { makeLineText($0.line, seen) }

        VStack(spacing: 8.2) {
            if let logoUrl {
                TitleWordmark(shell.pictures, logoURL: logoUrl, title: activeTitle?.tile.name ?? "", box: CGSize(width: 167.4, height: 72.2), fontSize: 20, stand: .center)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 220)
            } else if let titleName = activeTitle?.tile.name {
                // The gate's art carousel behind this is decoration: the title it shows is named
                // here, by its treatment or by these words.
                Text(titleName)
                    .brand(20, 700)
                    .foregroundStyle(.white)
                    .lineLimit(2)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 220)
            }

            if let lineText {
                Text(lineText)
                    .brand(14, 700)
                    .foregroundStyle(.white)
                    .lineLimit(1)
            }
        }
        .frame(width: width, height: blockBottom, alignment: .bottom)
        .transition(.opacity)
        .id(currentIndex)
    }

    // MARK: - Label Block

    @ViewBuilder
    private func labelBlock(width: CGFloat, row1Top: CGFloat) -> some View {
        let displayText = isManaging ? seen.say("profiles.manage") : seen.say("profiles.choose.phone")

        Text(displayText)
            .brand(14, 400)
            .foregroundStyle(Color.white.opacity(0.70))
            .lineLimit(1)
            .position(x: width / 2.0, y: row1Top - 20.7)
            // This line is what the whole page is for, so a reader can jump to it.
            .accessibilityAddTraits(.isHeader)
    }

    // MARK: - Arc Sheet

    @ViewBuilder
    private func arcSheet(width: CGFloat, height: CGFloat, apexY: CGFloat) -> some View {
        let sheetH = height - apexY
        ZStack {
            if tintState != .neutral {
                tintState.sheetGradient(apexY: apexY, sheetHeight: sheetH)
                    .overlay(Color.white.opacity(0.10))
            } else {
                Plate
                    .overlay(Color.white.opacity(0.10))
            }
        }
        .clipShape(ArcSheetShape(apexY: apexY, radius: 1465.0, sag: 15.2))
        .frame(width: width, height: height)
    }

    // MARK: - Profile Grid

    @ViewBuilder
    private func profileGrid(width: CGFloat, row1Top: CGFloat, widthClass wc: WidthClass) -> some View {
        let columns: [GridItem] = switch wc {
        case .compact:
            Array(repeating: GridItem(.fixed(72), spacing: 40), count: 3)
        case .medium:
            Array(repeating: GridItem(.fixed(88), spacing: 36), count: 4)
        case .expanded:
            Array(repeating: GridItem(.fixed(96), spacing: 40), count: 5)
        }
        let gridWidth: CGFloat = switch wc {
        case .compact: 296
        case .medium: min(520, width - 48)
        case .expanded: min(680, width - 80)
        }

        LazyVGrid(columns: columns, alignment: .center, spacing: 0) {
            ForEach(seen.profiles, id: \.id) { profile in
                profileCell(profile).frame(height: grown(121.3), alignment: .top)
            }

            // Manage mode: Add Profile tile
            if isManaging && seen.profiles.count < Int(seen.limits.profilesMax) {
                addProfileCell().frame(height: grown(121.3), alignment: .top)
            }

            // Edit tile / Done button
            actionCell().frame(height: grown(121.3), alignment: .top)
        }
        .frame(width: gridWidth)
        .padding(.top, row1Top)
    }

    // MARK: - Grid Cells

    @ViewBuilder
    private func profileCell(_ profile: Profile) -> some View {
        Button {
            if isManaging {
                open(.profile(profile.id))
            } else if profile.hasPin_p {
                place?.show { PinSheet(profile: profile, shell: shell, seen: seen) { place?.close() } }
            } else {
                shell.act(.enterProfile(ActionEnterProfile(profile: profile.id)))
            }
        } label: {
            VStack(spacing: nameGap) {
                ZStack(alignment: .bottomTrailing) {
                    // Avatar box
                    ZStack {
                        ProfileAvatar(
                            pictures: shell.pictures,
                            profile: profile,
                            server: seen.server,
                            size: 72,
                            cornerRadius: Corner.card * 100.0 / 130.0
                        )

                        // Dimming + pencil overlay in manage mode
                        if isManaging {
                            Color.black.opacity(0.50)
                            Icon("icon_pencil", 26, tint: .white)
                        }
                    }
                    .frame(width: 72, height: 72)
                    .clipShape(RoundedRectangle(cornerRadius: Corner.card * 100.0 / 130.0))
                    .shadow(color: Color.black.opacity(0.24), radius: 8, x: 0, y: 7)

                    // Kids badge
                    if profile.kids {
                        Text(seen.say("profile.badge.kids"))
                            .brand(capped(8), 700)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 4)
                            .padding(.vertical, 1.5)
                            .background(Join, in: Capsule())
                            .overlay(Capsule().stroke(Color.white, lineWidth: 0.75))
                            .padding(4.7)
                    }
                }

                // Name
                Text(profile.name)
                    .brand(14, 700)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .frame(maxWidth: 88)

                // Lock icon
                if profile.hasPin_p {
                    Icon("icon_locked", 12, tint: .white.opacity(0.80))
                        .padding(.top, 2 - nameGap)
                }
            }
        }
        .buttonStyle(Pressed())
        // The padlock drawn under a locked profile's name, and the pencil drawn over its picture in
        // manage mode, are pictures: a person listening gets the name and nothing else unless the
        // cell says which it is. The locked form is the one `strings/` has words for.
        .says(
            profile.hasPin_p
                ? (seen.say("say.profile_locked")).fill("name", profile.name)
                : profile.name
        )
    }

    @ViewBuilder
    private func addProfileCell() -> some View {
        Button {
            open(.addProfile)
        } label: {
            VStack(spacing: nameGap) {
                ZStack {
                    Color.white.opacity(0.16)
                    Icon("icon_plus", 28, tint: .white)
                }
                .frame(width: 72, height: 72)
                .clipShape(RoundedRectangle(cornerRadius: Corner.card * 100.0 / 130.0))

                Text(seen.say("profile.add"))
                    .brand(14, 400)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .frame(maxWidth: 88)
            }
        }
        .buttonStyle(Pressed())
        // "Add Profile" is drawn under the plus, so the cell gathers it.
        .saysItsWords()
    }

    /// What Edit and Done stand on: the art's own colour, lighter.
    @ViewBuilder
    private var doneTile: some View {
        if tintState != .neutral {
            tintState.editTileColor.overlay(Color.white.opacity(0.20))
        } else {
            Color.white.opacity(0.16)
        }
    }

    @ViewBuilder
    private func actionCell() -> some View {
        Button {
            withAnimation(.easeInOut(duration: 0.25)) {
                isManaging.toggle()
            }
        } label: {
            VStack(spacing: nameGap) {
                ZStack {
                    if isManaging {
                        doneTile
                        Icon("icon_check", 24, tint: .white)
                    } else {
                        doneTile
                        Icon("icon_pencil", 23, tint: .white)
                    }
                }
                .frame(width: 72, height: 72)
                .clipShape(RoundedRectangle(cornerRadius: Corner.card * 100.0 / 130.0))

                let editLabel = isManaging ? seen.say("common.done") : seen.say("profiles.edit")
                Text(editLabel)
                    .brand(14, 400)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .frame(maxWidth: 88)
            }
        }
        .buttonStyle(Pressed())
        // "Edit" or "Done" is drawn under the pencil or the tick, so the cell gathers it, and which
        // of the two it says is what tells a person listening which way the gate stands.
        .saysItsWords()
    }

    // MARK: - Carousel & Data Loading

    private func loadGateData() async {
        if let gateText = await shell.read("/v1/profiles/gate") {
            gate = try? ProfileGate(serializedBytes: gateText)
            if let firstTitle = gate?.titles.first {
                await updateTint(for: firstTitle)
            }
        }
    }

    private func startCarousel() {
        carouselTask?.cancel()
        carouselTask = Task { @MainActor in
            // Initial Ken Burns zoom
            if !still { withAnimation(.linear(duration: 3.85)) { zoomScale = 1.08 } }

            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 3_850_000_000)
                guard !Task.isCancelled else { break }
                guard let count = gate?.titles.count, count > 1 else { continue }
                let nextIndex = (currentIndex + 1) % min(count, 3)

                withAnimation(.easeOut(duration: 0.35)) {
                    currentIndex = nextIndex
                }

                if let nextTitle = gate?.titles[safe: nextIndex] {
                    Task {
                        await updateTint(for: nextTitle)
                    }
                }

                if still { continue }
                zoomScale = 1.00
                withAnimation(.linear(duration: 3.85)) {
                    zoomScale = 1.08
                }
            }
        }
    }

    private func updateTint(for title: GateTitle) async {
        // `pixels: true` says what this is for: the tint is taken by reading the artwork's own
        // pixels back rather than by drawing it.
        //
        // It asks for a small box, and not for the box the gate draws the same address in. The
        // tint is one average colour over the lower half of the picture (`extractTintFromImage`),
        // which the width below is already more than enough to read; asking for the drawn box
        // would hand a full page of artwork to a filter that reduces it to four bytes. The two
        // reads were claimed here to be one fetch and one cache entry, and they never were: until
        // 2026-11-13 the key carried `pixels`, so this read and the drawing were two full-frame
        // decodes of the same artwork held side by side.
        guard let urlString = gateArtUrl(title.tile),
              case .painted(let held) = await shell.pictures.picture(wanted(urlString, tintBox, 1, pixels: true)),
              let image = held as? UIImage,
              let extracted = extractTintFromImage(image) else {
            return
        }

        await MainActor.run {
            withAnimation(.easeInOut(duration: 0.55)) {
                tintState = extracted
            }
        }
    }
}

// MARK: - Image & Line Helpers

/// The box a picture is read in when all that is wanted from it is its average colour. Already in
/// pixels - a tint does not scale with the screen the way a drawing does.
let tintBox = CGSize(width: 320, height: 320)

private func gateArtUrl(_ tile: Tile) -> String? {
    if let artUrl = tile.images.first(where: { $0.role == .art })?.url {
        return artUrl
    }
    return tall(tile.images) ?? wide(tile.images)
}

private func gateLogoUrl(_ tile: Tile) -> String? {
    logo(tile.images)
}

@MainActor
private func makeLineText(_ line: GateLine, _ seen: Seen) -> String? {
    switch line.kind {
    case .coming:
        guard let day = (line.hasDate ? line.date : nil)?.rawValue else { return nil }
        let dateText = formatGateDate(day, Speaking.code)
        let pattern = seen.say("gate.coming")
        return pattern.isEmpty ? nil : pattern.fill("date", dateText)
    case .seasonsComing:
        guard let day = (line.hasDate ? line.date : nil)?.rawValue else { return nil }
        let dateText = formatGateDate(day, Speaking.code)
        let pattern = seen.say("gate.seasons_coming")
        return pattern.isEmpty ? nil : pattern.fill("date", dateText)
    case .ranked:
        guard let rank = line.hasRank ? line.rank : nil else { return nil }
        let rankStr = number(rank)
        let isTV = line.media == .tv
        let key = isTV ? "gate.ranked.series" : "gate.ranked.films"
        let pattern = seen.say(key)
        return pattern.isEmpty ? nil : pattern.fill("rank", rankStr)
    case .none:
        return nil
    default:
        return nil
    }
}

// MARK: - PIN Sheet

/// Why a PIN did not open the profile: the notice in its own words, since a locked profile and a
/// lost connection are not a wrong PIN. The host has already turned the notice into words.
@MainActor func pinRefusal(_ seen: Seen) -> String {
    let said = seen.notice ?? ""
    return said.isEmpty ? seen.say("error.pin_wrong") : said
}

/// One PIN submission at a time. A notice that was already visible cannot finish it.
struct ProfilePinAttempt {
    private var noticeCount: Int?

    var waiting: Bool { noticeCount != nil }

    mutating func begin(at notices: Int) -> Bool {
        guard !waiting else { return false }
        noticeCount = notices
        return true
    }

    mutating func refused(at notices: Int) -> Bool {
        guard let noticeCount, notices > noticeCount else { return false }
        self.noticeCount = nil
        return true
    }
}

/// Asks for the PIN of a locked profile: whose it is, a box for each digit, and why not when it is
/// not right. The last digit sends it.
public struct PinSheet: View {
    let profile: Profile
    let shell: Shell
    let seen: Seen
    let onDismiss: () -> Void

    @State private var pin = ""
    @State private var attempt = ProfilePinAttempt()
    @State private var wrong: String?

    public init(profile: Profile, shell: Shell, seen: Seen, onDismiss: @escaping () -> Void) {
        self.profile = profile
        self.shell = shell
        self.seen = seen
        self.onDismiss = onDismiss
    }

    public var body: some View {
        VStack(spacing: 20) {
            HStack {
                Spacer()
                RoundClose(says: seen.say("say.close"), go: onDismiss)
            }
            VStack(spacing: 10) {
                ProfileAvatar(pictures: shell.pictures, profile: profile, server: seen.server, size: 64, cornerRadius: Corner.card)
                Text(profile.name).brand(17, 700).foregroundStyle(.white)
            }
            .padding(.top, -28)
            Text(seen.say("profile.pin.enter"))
                .brand(17, 600)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
                .accessibilityAddTraits(.isHeader)
            PinBoxes(
                digits: pinDigits(seen),
                pin: Binding(get: { pin }, set: { if !attempt.waiting { pin = $0 } }),
                wrong: wrong != nil,
                says: seen.say("say.pin"),
                full: send
            )
            Wrong(word: wrong).multilineTextAlignment(.center)
        }
        .padding(.horizontal, 16)
        .padding(.top, 10)
        .padding(.bottom, 24)
        .frame(maxWidth: 560)
        .frame(maxWidth: .infinity)
        .background {
            UnevenRoundedRectangle(topLeadingRadius: Corner.card, topTrailingRadius: Corner.card)
                .fill(sheetFill)
                .ignoresSafeArea(edges: .bottom)
        }
        .frame(maxHeight: .infinity, alignment: .bottom)
        .onChange(of: seen.notices) { _, now in
            // One that was already there is somebody else's.
            guard attempt.refused(at: now) else { return }
            pin = ""
            wrong = pinRefusal(seen)
        }
        // A sheet opened over the page the profile lands on is not taken away by the page moving.
        .onChange(of: seen.active) { _, now in
            if attempt.waiting, now == profile.id { onDismiss() }
        }
    }

    private func send(_ typed: String) {
        guard attempt.begin(at: seen.notices) else { return }
        wrong = nil
        shell.act(.enterProfile(ActionEnterProfile(pin: typed, profile: profile.id)))
    }
}

public typealias Gate = GateView
