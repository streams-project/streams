import Contract
import Ports
import SwiftUI
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

private func bestImage(_ images: [Contract.Image], needs pixels: Int, role: ImageRole? = nil) -> Contract.Image? {
    var first: Contract.Image?
    var enough: Contract.Image?
    var widest: Contract.Image?
    for image in images where role == nil || image.role == role {
        if first == nil { first = image }
        guard image.hasWidth, image.width > 0 else { continue }
        if image.width > (widest?.width ?? 0) { widest = image }
        if Int(image.width) >= pixels, enough.map({ image.width < $0.width }) ?? true { enough = image }
    }
    return enough ?? widest ?? first
}

/// The picture for a wide place.
public func wide(_ images: [Contract.Image]?, pixels: Int = .max) -> String? {
    PictureKind.wide.url(in: images ?? [], pixels: pixels)
}

/// The picture for a tall place.
public func tall(_ images: [Contract.Image]?, pixels: Int = .max) -> String? {
    PictureKind.tall.url(in: images ?? [], pixels: pixels)
}

/// The title's own logo, when the catalogue has one.
public func logo(_ images: [Contract.Image]?, pixels: Int = .max) -> String? {
    bestImage(images ?? [], needs: pixels, role: .logo)?.url
}

/// The existing artwork preferences for wide cards, posters and the profile gate.
public enum PictureKind: Equatable, Sendable {
    case wide, titledCard, tall, gate

    private var roles: [ImageRole] {
        switch self {
        case .wide: [.backdrop, .still, .poster]
        case .titledCard: [.card, .backdrop, .still, .poster]
        case .tall: [.poster, .backdrop, .still]
        case .gate: [.art, .poster, .backdrop, .still]
        }
    }

    public func url(in images: [Contract.Image], pixels: Int = .max) -> String? {
        for role in roles {
            if let image = bestImage(images, needs: pixels, role: role) { return image.url }
        }
        return nil
    }

    public func request(in images: [Contract.Image], box: CGSize, scale: CGFloat, fit: Bool = false) -> Want? {
        for role in roles {
            // Match the renderer's fit/fill operation. A cropped picture can extend beyond one
            // edge of the box, and its entire bitmap needs to retain enough pixels for that crop.
            let ratio: CGFloat = role == .poster || role == .art ? 2 / 3 : 16 / 9
            var drawing = box
            if box.width.isFinite, box.height.isFinite, box.width > 0, box.height > 0 {
                let widthAtBoxHeight = box.height * ratio
                let width = fit ? min(box.width, widthAtBoxHeight) : max(box.width, widthAtBoxHeight)
                drawing = CGSize(width: width, height: width / ratio)
            }
            guard let image = bestImage(images, needs: pictureWidth(drawing.width, scale), role: role) else { continue }
            guard !image.url.isEmpty else { return nil }
            return wanted(image.url, image.hasWidth && image.width > 0 ? drawing : box, scale)
        }
        return nil
    }
}

public func pictureWidth(_ points: CGFloat, _ scale: CGFloat) -> Int {
    let pixels = (points * max(scale, 1)).rounded(.up)
    return pixels.isFinite && pixels > 0 && pixels < 1_000_000 ? Int(pixels) : .max
}

/// Preserve the order of distinct pictures while picking one size of each. The server puts
/// width variants under w{width}/, keeping the rest of the address for the underlying picture.
public func pictureSequence(_ images: [Contract.Image], pixels: Int = .max) -> [String] {
    var groups: [String: [Contract.Image]] = [:]
    var order: [String] = []
    for image in images {
        var key = image.url
        if image.hasWidth, var address = URLComponents(string: image.url) {
            var parts = address.percentEncodedPath.components(separatedBy: "/")
            if let at = parts.dropLast().lastIndex(of: "w\(image.width)") {
                parts.remove(at: at)
                address.percentEncodedPath = parts.joined(separator: "/")
                key = address.string ?? key
            }
        }
        if groups[key] == nil { order.append(key) }
        groups[key, default: []].append(image)
    }
    return order.compactMap { key in bestImage(groups[key] ?? [], needs: pixels)?.url }
}

/// The box a picture will fill, as the pixels it covers on this screen.
///
/// Points times the screen's scale, because the port's box is in pixels and a 120 point tile on a
/// phone is 360 of them. A side that is not a number, or is not positive - a layout that says
/// `maxWidth: .infinity`, a measure that has not happened yet - is 0, which the port reads as the
/// picture's own size: no box is the one safe answer, because a box guessed too small decodes a
/// picture too blurry to draw and there is no second chance at it.
public func inPixels(_ box: CGSize, _ scale: CGFloat) -> (wide: Int, high: Int) {
    func side(_ length: CGFloat) -> Int {
        guard length.isFinite, length > 0, length < 100_000 else { return 0 }
        return Int((length * max(scale, 1)).rounded())
    }
    return (side(box.width), side(box.height))
}

/// One picture wanted, in the box the drawing will fill.
///
/// Written once because every draw site has to ask the same way: a warm read and the draw that
/// follows it land on one cache entry only while both name the same box (`Adapters/Pictures.swift`
/// files a picture under the rung its box falls on).
public func wanted(_ url: String, _ box: CGSize, _ scale: CGFloat, pixels: Bool = false) -> Want {
    let (wide, high) = inPixels(box, scale)
    return Want(url: url, wide: wide, high: high, pixels: pixels)
}

/// The picture at an address, drawn, with nothing of how it was fetched in here.
///
/// The port answers with whatever its adapter decoded. This family's adapter hands over a `UIImage`
/// (`Adapters/Pictures.swift`), which is a fact about the adapter and not about the port, so a
/// picture that is anything else is read as no picture at all rather than as a crash.
public func drawn(_ picture: Ports.Picture?) -> SwiftUI.Image? {
    #if canImport(UIKit)
    guard case .painted(let held) = picture, let image = held as? UIImage else { return nil }
    return SwiftUI.Image(uiImage: image)
    #elseif canImport(AppKit)
    guard case .painted(let held) = picture, let image = held as? NSImage else { return nil }
    return SwiftUI.Image(nsImage: image)
    #else
    return nil
    #endif
}

/// A picture filling its box, or fitting it.
///
/// A picture is decoration unless it is given words. Every place this is drawn - a tile, a hero, a
/// face, a billboard - already draws the title's name, or sits inside a control that carries it, so
/// the picture repeats what is said beside it. `says` is for the one case that does not: a picture
/// that is the only thing on screen saying what it is. Leaving it out hides the picture from a
/// screen reader, which is the right answer for the rest and is why it is the default.
///
/// The picture comes through the ``Ports/Pictures`` port, which is taken by value and has no
/// default: a draw site that has no port to hand does not compile, which is the only way a seam
/// like this stays plugged in. What is left here is what a surface is for - a box, a shape, words
/// for a reader, and a picture drawn once the port answers.
public struct Art: SwiftUI.View {
    public let url: String?
    /// The box this picture will fill, in points, as the layout around it sets it.
    ///
    /// No default. A box that could be left out would be left out - it is the same seam the port
    /// itself refuses to default (`Ports/Pictures`), and the cost of forgetting it is invisible:
    /// nothing on screen looks wrong when a 1000 by 1500 poster is held whole behind a 119 point
    /// tile. A site with no fixed box of its own passes the widest it can be drawn at; a side of 0
    /// says the picture's own size and is read as a mistake by `PicturesTests`.
    public var box: CGSize
    public var fit: Bool
    /// How far down the picture is held where its box is wider than it is: 0 keeps its top, 1 its foot.
    public var hold: CGFloat = 0.5
    /// Runs once the picture is there, or once it is certain there will not be one. Both answers
    /// end a wait, and a screen that waits on a picture that is not coming never draws.
    public var loaded: (() -> Void)?
    /// Words for a picture that carries meaning of its own. From `strings/` or the catalogue.
    public var says: String = ""

    private let pictures: Ports.Pictures
    private var variants: [Contract.Image]?
    private var kind: PictureKind = .wide
    private var fallbackBox: CGSize?
    private var fallbackKind: PictureKind?
    /// The picture this view read, and the address it is of. Both, because a lazy row hands one of
    /// these views to a second address as the viewer scrolls, and a picture kept without its
    /// address would be drawn under the wrong title until the next read landed.
    @State private var shown: SwiftUI.Image?
    @State private var shownFor: Want?
    @State private var shownSource: String?
    /// How many pixels a point is on the screen this is drawn on, so the box reaches the port in
    /// the unit the port asks for. Read from the environment rather than from the screen, because
    /// a view knows which screen it is on and `UIScreen.main` does not.
    @Environment(\.displayScale) private var scale

    public init(_ pictures: Ports.Pictures, _ url: String?, box: CGSize, fit: Bool = false, hold: CGFloat = 0.5, says: String = "") {
        self.hold = hold
        self.pictures = pictures
        self.url = url
        self.box = box
        self.fit = fit
        self.says = says
    }

    public init(_ pictures: Ports.Pictures, _ url: String?, box: CGSize, loaded: @escaping () -> Void) {
        self.pictures = pictures
        self.url = url
        self.box = box
        self.fit = false
        self.loaded = loaded
    }

    public init(
        _ pictures: Ports.Pictures, images: [Contract.Image], box: CGSize,
        kind: PictureKind = .wide, fit: Bool = false, fallbackBox: CGSize? = nil,
        fallbackKind: PictureKind? = nil
    ) {
        self.init(pictures, kind.url(in: images), box: box, fit: fit)
        self.variants = images
        self.kind = kind
        self.fallbackBox = fallbackBox
        self.fallbackKind = fallbackKind
    }

    private var request: Want? {
        if let variants { return kind.request(in: variants, box: box, scale: scale, fit: fit) }
        guard let url, !url.isEmpty else { return nil }
        return wanted(url, box, scale)
    }

    private var fallback: SwiftUI.Image? {
        guard let variants, let fallbackBox,
              let request = (fallbackKind ?? kind).request(in: variants, box: fallbackBox, scale: scale,
                                                          fit: fallbackKind == .tall ? false : fit) else { return nil }
        return drawn(pictures.kept(request))
    }

    public var body: some SwiftUI.View {
        let request = request
        // A cached bitmap can draw in the first frame. During a resize, keep the same title's
        // old bitmap visible until the new one arrives.
        let now = (shownFor == request ? shown : nil)
            ?? request.flatMap { drawn(pictures.kept($0)) }
            ?? (shownSource == url ? shown : nil)
            ?? fallback
        return Color.clear
            .overlay {
                if let now {
                    Canvas { context, size in
                        let resolved = context.resolve(now)
                        let natural = resolved.size
                        guard natural.width > 0, natural.height > 0, size.width > 0, size.height > 0 else { return }
                        let scale = fit
                            ? min(size.width / natural.width, size.height / natural.height)
                            : max(size.width / natural.width, size.height / natural.height)
                        let drawSize = CGSize(width: natural.width * scale, height: natural.height * scale)
                        let origin = CGPoint(
                            x: (size.width - drawSize.width) / 2,
                            y: (size.height - drawSize.height) * hold
                        )
                        context.draw(resolved, in: CGRect(origin: origin, size: drawSize))
                    }
                }
            }
            .clipped()
            .modifier(Says(words: says))
            .task(id: request) {
                guard let request else { return }
                await read(request, keeping: now)
            }
    }

    private func read(_ request: Want, keeping previous: SwiftUI.Image?) async {
        if shownFor == request, shown != nil {
            loaded?()
            return
        }
        if let cached = drawn(pictures.kept(request)) {
            shown = cached
            shownFor = request
            shownSource = url
            loaded?()
            return
        }
        if shownSource != url, let previous {
            shown = previous
            shownFor = nil
            shownSource = url
        }
        if shownFor?.url == request.url {
            // A window drag can change the box every frame. Keep the old frame while it settles.
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
        }
        let answer = await pictures.picture(request)
        guard !Task.isCancelled else { return }
        if let picture = drawn(answer) {
            shown = picture
            shownFor = request
            shownSource = url
        }
        loaded?()
    }
}

/// Words for a picture, or none at all. Written once so the three pictures below answer the
/// question the same way: words a person hears, or gone from the tree entirely. An empty label set
/// on a picture would leave a reader stopping on it with nothing to read - measured on iPhone 17 on
/// 2026-11-12 - which is the one answer that is worse than both.
private struct Says: ViewModifier {
    let words: String

    func body(content: Content) -> some SwiftUI.View {
        if words.isEmpty {
            content.accessibilityHidden(true)
        } else {
            content.accessibilityLabel(words)
        }
    }
}

/// One of the brand's icons, tinted.
///
/// An icon is decoration unless it is given words, because almost every one here is drawn beside
/// the word it stands for or inside a control that carries it. The default is not a convenience:
/// measured through `Tests/Heard` on 2026-11-12, an unmarked `Icon("icon_search", 34)` is read out
/// as "icon_search" - the asset's own file name, in no language - and there are hundreds of them.
///
/// `says` is for an icon that is the whole of a control, where the control itself cannot carry the
/// words. Most icon-only controls should instead label the control (`says(_:)` in `Says.swift`), so
/// the words belong to the thing that is pressed.
public struct Icon: SwiftUI.View {
    public let name: String
    public let size: CGFloat
    public var tint: Color
    /// Words for an icon that carries meaning on its own. From `strings/`, never written here.
    public var says: String = ""

    public init(_ name: String, _ size: CGFloat, tint: Color = .white, says: String = "") {
        self.name = name
        self.size = size
        self.tint = tint
        self.says = says
    }

    public var body: some SwiftUI.View {
        iconImage(name)
            .renderingMode(.template)
            .resizable()
            .aspectRatio(contentMode: .fit)
            .frame(width: size.ref, height: size.ref)
            .foregroundStyle(tint)
            .flipsForRightToLeftLayoutDirection(name == "icon_back" || name == "icon_leave")
            .modifier(Says(words: says))
    }
}

private func iconImage(_ name: String) -> SwiftUI.Image {
    #if canImport(AppKit) && !canImport(UIKit)
    if let url = Bundle.module.url(forResource: name, withExtension: "svg", subdirectory: "Icons.xcassets/\(name).imageset"),
       let ns = NSImage(contentsOf: url) {
        ns.isTemplate = true
        return SwiftUI.Image(nsImage: ns)
    }
    #endif
    return SwiftUI.Image(name, bundle: .module)
}

private func markImage() -> SwiftUI.Image {
    #if canImport(AppKit) && !canImport(UIKit)
    if let url = Bundle.module.url(forResource: "mark", withExtension: "svg", subdirectory: "Brand.xcassets/mark.imageset"),
       let ns = NSImage(contentsOf: url) {
        return SwiftUI.Image(nsImage: ns)
    }
    #endif
    return SwiftUI.Image("mark", bundle: .module)
}

/// The brand's mark and name in one drawing, at the height a bar gives it. Decoration, like the mark.
/// The Mac's alone: it is read from its file.
#if canImport(AppKit) && !canImport(UIKit)
public struct Lockup: SwiftUI.View {
    private static let drawing = Bundle.module.url(forResource: "lockup", withExtension: "svg").flatMap(NSImage.init(contentsOf:))
    public let high: CGFloat

    public init(_ high: CGFloat) { self.high = high }

    /// How wide it stands at a height, for what has to keep clear of it.
    public static func wide(_ high: CGFloat) -> CGFloat {
        guard let size = drawing?.size, size.height > 0 else { return high }
        return high * size.width / size.height
    }

    public var body: some SwiftUI.View {
        if let drawing = Self.drawing, drawing.size.height > 0 {
            SwiftUI.Image(nsImage: drawing).resizable()
                .frame(width: Self.wide(high), height: high)
                .accessibilityHidden(true)
        } else {
            Mark(high)
        }
    }
}
#endif

/// The brand's mark, from brand.json at build time.
///
/// Always decoration, with no way to give it words: every place it is drawn has the page's own name
/// beside it, saying the same thing. Unmarked it was read out as "mark" (measured 2026-11-12). A
/// place that needs the brand's name spoken needs the name, from `brand.json`, not this picture.
public struct Mark: SwiftUI.View {
    public let size: CGFloat

    public init(_ size: CGFloat) {
        self.size = size
    }

    public var body: some SwiftUI.View {
        markImage()
            .resizable()
            .aspectRatio(contentMode: .fit)
            .frame(width: size.ref, height: size.ref)
            .accessibilityHidden(true)
    }
}

/// Resolves a profile's avatar path (relative `/avatars/...` or absolute `https://...`) against
/// the bound server URL so `Pictures` receives a valid URL with scheme.
public func resolveAvatarURL(_ avatar: String?, server: String) -> String? {
    guard let raw = avatar?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else {
        return nil
    }
    if raw.hasPrefix("http://") || raw.hasPrefix("https://") {
        return raw
    }
    if raw.hasPrefix("/") {
        let base = server.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        return base.isEmpty ? nil : base + raw
    }
    return nil
}

/// Bundled brand profile avatar names (copied from `brand/<name>/avatars/` by `write-brand.py`).
public let bundledBrandAvatarNames: [String] = [
    "sky", "orange", "violet", "lime", "pink", "yellow", "fern", "moss", "leaf", "grey",
]

public func bundledAvatarImage(named name: String) -> SwiftUI.Image? {
    let clean = name
        .replacingOccurrences(of: "/avatars/", with: "")
        .replacingOccurrences(of: ".webp", with: "")
    guard let url = Bundle.module.url(forResource: clean, withExtension: "webp", subdirectory: "BrandAvatars")
        ?? Bundle.module.url(forResource: clean, withExtension: "webp") else {
        return nil
    }
    #if canImport(AppKit) && !canImport(UIKit)
    guard let ns = NSImage(contentsOf: url) else { return nil }
    return SwiftUI.Image(nsImage: ns)
    #elseif canImport(UIKit)
    guard let ui = UIImage(contentsOfFile: url.path) else { return nil }
    return SwiftUI.Image(uiImage: ui)
    #else
    return nil
    #endif
}

private func deterministicAvatarName(for profile: Profile) -> String {
    let key = profile.id.isEmpty ? profile.name : profile.id
    var hash: UInt64 = 5381
    for byte in key.utf8 {
        hash = ((hash << 5) &+ hash) &+ UInt64(byte)
    }
    let pool: [String] = profile.kids
        ? ["lime", "orange", "yellow", "pink", "fern", "leaf"]
        : ["sky", "violet", "orange", "moss", "yellow", "pink", "fern", "grey"]
    return pool[Int(hash % UInt64(pool.count))]
}

/// Renders a profile's real avatar: explicit server avatar via `Pictures` (with relative `/avatars/...`
/// resolved against `server`), falling back first to the brand's bundled original avatars and only
/// then to an initial letter if a custom brand ships no avatars.
public struct ProfileAvatar: SwiftUI.View {
    let pictures: Ports.Pictures
    let profile: Profile
    let server: String
    let size: CGFloat
    let cornerRadius: CGFloat

    public init(
        pictures: Ports.Pictures,
        profile: Profile,
        server: String,
        size: CGFloat,
        cornerRadius: CGFloat = Corner.field
    ) {
        self.pictures = pictures
        self.profile = profile
        self.server = server
        self.size = size
        self.cornerRadius = cornerRadius
    }

    public var body: some SwiftUI.View {
        let rawAvatar = profile.hasAvatar ? profile.avatar : nil
        let remoteURL = resolveAvatarURL(rawAvatar, server: server)
        let localMatch = rawAvatar.flatMap { bundledAvatarImage(named: $0) }
        let defaultBundled = bundledAvatarImage(named: deterministicAvatarName(for: profile))

        ZStack {
            RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                .fill(
                    LinearGradient(
                        colors: profile.kids
                            ? [Color(red: 0.90, green: 0.25, blue: 0.22), Color(red: 0.65, green: 0.14, blue: 0.18)]
                            : [Accent, Color(red: 0.12, green: 0.28, blue: 0.68)],
                        startPoint: .topLeading,
                        endPoint: .bottomTrailing
                    )
                )

            if let fallbackImage = localMatch ?? defaultBundled {
                fallbackImage
                    .resizable()
                    .scaledToFill()
                    .frame(width: size, height: size)
            } else {
                Text(String(profile.name.prefix(1)).uppercased())
                    .brand(BrandFont.fixed(max(12, (size * 0.42).rounded())), 800)
                    .foregroundStyle(.white)
            }

            if let remoteURL {
                Art(pictures, remoteURL, box: CGSize(width: size, height: size))
                    .frame(width: size, height: size)
            }
        }
        .frame(width: size, height: size)
        .clipShape(RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
        .accessibilityHidden(true)
    }
}

/// Renders a title's graphic logo when it actually decodes, falling back cleanly and immediately
/// to bold display typography when no logo URL exists or the logo image fails to load.
public struct TitleWordmark: SwiftUI.View {
    let pictures: Ports.Pictures
    let logoURL: String?
    let title: String
    let box: CGSize
    let fontSize: CGFloat
    /// The line the words stand on, where a page has measured one. It has no shadow: the page shades the picture.
    let line: CGFloat?
    let weight: Int
    let lines: Int
    /// Where a treatment smaller than its box stands in it.
    let stand: Alignment
    let fallback: Want?

    @State private var shown: SwiftUI.Image?
    @State private var shownFor: String?
    @Environment(\.displayScale) private var scale

    public init(
        _ pictures: Ports.Pictures,
        logoURL: String?,
        title: String,
        box: CGSize,
        fontSize: CGFloat,
        line: CGFloat? = nil,
        weight: Int = 800,
        lines: Int = 2,
        stand: Alignment = .leading,
        fallback: Want? = nil
    ) {
        self.stand = stand
        self.fallback = fallback
        self.line = line
        self.weight = weight
        self.lines = lines
        self.pictures = pictures
        self.logoURL = logoURL
        self.title = title
        self.box = box
        self.fontSize = fontSize
    }

    private func inHand() -> SwiftUI.Image? {
        guard let logoURL, !logoURL.isEmpty else { return nil }
        return drawn(pictures.kept(wanted(logoURL, box, scale)))
    }

    public var body: some SwiftUI.View {
        let resolved = (shownFor == logoURL ? shown : nil) ?? inHand() ?? fallback.flatMap { drawn(pictures.kept($0)) }
        Group {
            if let resolved {
                resolved
                    .resizable()
                    .scaledToFit()
                    .frame(maxWidth: box.width, maxHeight: box.height, alignment: stand)
                    .accessibilityLabel(title)
            } else if let line {
                Text(title).line(fontSize, weight, high: line).foregroundStyle(.white).lineLimit(lines)
            } else {
                Text(title)
                    .brand(BrandFont.fixed(fontSize), 800)
                    .foregroundStyle(.white)
                    .lineLimit(2)
                    .shadow(color: .black.opacity(0.55), radius: 10, y: 2)
            }
        }
        .task(id: logoURL) {
            guard let logoURL, !logoURL.isEmpty else {
                shown = nil
                shownFor = nil
                return
            }
            if (shownFor == logoURL && shown != nil) || inHand() != nil {
                return
            }
            let answer = await pictures.picture(wanted(logoURL, box, scale))
            guard !Task.isCancelled else { return }
            if let img = drawn(answer) {
                shown = img
                shownFor = logoURL
            } else {
                shown = nil
                shownFor = logoURL
            }
        }
    }
}
