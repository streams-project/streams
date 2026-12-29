// The brand's colours and text. brand.json is the source; these equal Theme.kt.
import CoreText
import Ports
import SwiftUI
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

public let Back = Color(red: 0x14 / 255.0, green: 0x14 / 255.0, blue: 0x14 / 255.0)
public let Plate = Color(red: 0x18 / 255.0, green: 0x18 / 255.0, blue: 0x18 / 255.0)
public let Raised = Color(red: 0x26 / 255.0, green: 0x26 / 255.0, blue: 0x26 / 255.0)
public let Muted = Color(red: 0xA3 / 255.0, green: 0xA3 / 255.0, blue: 0xA3 / 255.0)
public let Accent = Color(red: 0x2F / 255.0, green: 0x6B / 255.0, blue: 0xFF / 255.0)
public let Join = Color(red: 0xE5 / 255.0, green: 0x35 / 255.0, blue: 0x2B / 255.0)

/// The brand's text. A variable font, so every weight comes from one file.
public enum BrandFont {
    private static let wght = 0x7767_6874
    private static let face: CTFontDescriptor? = {
        guard let url = Bundle.module.url(forResource: "inter", withExtension: "ttf") else { return nil }
        CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
        let found = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as? [CTFontDescriptor]
        return found?.first
    }()
    #if canImport(UIKit)
    nonisolated(unsafe) private static var made: [Int: UIFont] = [:]
    #elseif canImport(AppKit)
    nonisolated(unsafe) private static var made: [Int: NSFont] = [:]
    #endif

    /// How much larger this language's text is drawn (`language.text_scale`; Arabic reads small
    /// beside Latin at one size). Set from the words as they arrive.
    nonisolated(unsafe) public static var scale: CGFloat = 1

    /// How large the viewer asked the system to set text, as a share of its usual size. 1 on every
    /// app that does not set it.
    nonisolated(unsafe) public static var asked: CGFloat = 1

    /// The size words of a reference size are drawn at, for this language and this viewer. Words
    /// larger than a page's own grow by as many points as those do and not by the same share, as the
    /// system's own headings do.
    public static func drawn(_ size: CGFloat) -> CGFloat {
        (size + min(size, 17) * (asked - 1)) * scale
    }

    /// The reference size whose words come out at this size whatever the viewer asked for: a letter
    /// inside a picture, a name inside a box, the words of a film, which have a size of their own.
    public static func fixed(_ size: CGFloat) -> CGFloat {
        size <= 17 * asked ? size / asked : size - 17 * (asked - 1)
    }

    /// How wide these words are, to the fraction. SwiftUI takes a line up to the next pixel, which adds
    /// up along a bar of words.
    public static func wide(_ words: String, _ size: CGFloat, _ weight: Int = 400) -> CGFloat {
        _ = of(size, weight)
        guard let font = made[Int(drawn(size) * 10) * 1000 + weight] else { return 0 }
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: words, attributes: [.font: font]))
        return CTLineGetTypographicBounds(line, nil, nil, nil)
    }

    /// The outline of these words on one line, from their own baseline and up, and how wide they are.
    public static func outline(_ words: String, _ size: CGFloat, _ weight: Int) -> (path: CGPath, wide: CGFloat) {
        let path = CGMutablePath()
        _ = of(size, weight)
        guard let font = made[Int(drawn(size) * 10) * 1000 + weight] else { return (path, 0) }
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: words, attributes: [.font: font]))
        for run in CTLineGetGlyphRuns(line) as? [CTRun] ?? [] {
            let count = CTRunGetGlyphCount(run)
            var glyphs = [CGGlyph](repeating: 0, count: count), places = [CGPoint](repeating: .zero, count: count)
            CTRunGetGlyphs(run, CFRange(), &glyphs)
            CTRunGetPositions(run, CFRange(), &places)
            // The face a run is set in, which is another one for digits this face does not have.
            guard let face = (CTRunGetAttributes(run) as NSDictionary)[kCTFontAttributeName] else { continue }
            for (glyph, place) in zip(glyphs, places) {
                var to = CGAffineTransform(translationX: place.x, y: place.y)
                if let one = CTFontCreatePathForGlyph(face as! CTFont, glyph, &to) { path.addPath(one) }
            }
        }
        return (path, CTLineGetTypographicBounds(line, nil, nil, nil))
    }

    /// How high the system sets a line of this face with nothing added: what stands over the line and
    /// what hangs under it (`hhea` in the file), each to a whole point.
    static func natural(_ size: CGFloat) -> CGFloat {
        (drawn(size) * 1984 / 2048).rounded() + (drawn(size) * 494 / 2048).rounded()
    }

    /// Inter at a reference size and a weight from 400 to 800.
    public static func of(_ size: CGFloat, _ weight: Int = 400) -> Font {
        let size = drawn(size)
        let key = Int(size * 10) * 1000 + weight
        if let kept = made[key] { return Font(kept) }
        guard let face else { return .system(size: size) }
        let set = CTFontDescriptorCreateCopyWithAttributes(
            face,
            [kCTFontVariationAttribute: [wght: weight]] as CFDictionary
        )
        #if canImport(UIKit)
        let font = CTFontCreateWithFontDescriptor(set, size, nil) as UIFont
        #elseif canImport(AppKit)
        let font = CTFontCreateWithFontDescriptor(set, size, nil) as NSFont
        #endif
        made[key] = font
        return Font(font)
    }
}

extension Text {
    /// Brand text at a reference size and weight.
    public func brand(_ size: CGFloat, _ weight: Int = 400) -> Text {
        font(BrandFont.of(size, weight))
    }

    /// Brand text whose every line is this high, the words in the middle of it, as a style sheet's
    /// `line-height` sets them.
    public func line(_ size: CGFloat, _ weight: Int = 400, high: CGFloat) -> some View {
        let spare = high - BrandFont.natural(size)
        return brand(size, weight).lineSpacing(max(0, spare)).padding(.vertical, spare / 2)
    }
}

extension Seen {
    /// A word of the interface, or nothing while the words are still on their way.
    @MainActor public func say(_ key: String) -> String {
        words[key] ?? ""
    }
}

extension String {
    /// A word's `{name}` place filled with a value, isolated (U+2068, U+2069) so a number, a title
    /// or an address keeps its own order inside a line of either direction.
    public func fill(_ name: String, _ value: Any) -> String {
        let text = value is any BinaryInteger ? number(value) : "\(value)"
        return replacingOccurrences(of: "{\(name)}", with: "\u{2068}\(text)\u{2069}")
    }
}

/// How the interface's language writes numbers and counts: its code (for plural forms) and its
/// digits (`language.digits` in its strings: `arab` for Arabic-Indic ٠-٩, `arabext` for Eastern
/// Arabic-Indic / Persian ۰-۹, `latn` for Western 0-9). The app sets both as the words arrive.
public enum Speaking {
    nonisolated(unsafe) public static var code = "en"
    nonisolated(unsafe) public static var digits = "latn"
    public static var arabicDigits: Bool {
        get { digits == "arab" }
        set { digits = newValue ? "arab" : "latn" }
    }
}

/// A number as the interface's language writes it.
public func number(_ value: Any) -> String {
    let plain = "\(value)"
    let offset: UInt32? = switch Speaking.digits {
    case "arab": 0x0660
    case "arabext": 0x06F0
    default: nil
    }
    guard let offset else { return plain }
    return String(plain.map { c -> Character in
        guard let digit = c.wholeNumberValue, c.isASCII else { return c }
        return Character(UnicodeScalar(offset + UInt32(digit))!)
    })
}

/// The plural form a count takes in a language, as CLDR names them: zero, one, two, few, many, other.
public func pluralOf(_ n: Int, _ lang: String) -> String {
    switch lang.split(separator: "-").first.map(String.init) ?? lang {
    case "ar":
        if n == 0 { return "zero" }
        if n == 1 { return "one" }
        if n == 2 { return "two" }
        if (3...10).contains(n % 100) { return "few" }
        if (11...99).contains(n % 100) { return "many" }
        return "other"
    case "ru", "uk":
        if n % 10 == 1 && n % 100 != 11 { return "one" }
        if (2...4).contains(n % 10) && !(12...14).contains(n % 100) { return "few" }
        return "many"
    case "pl":
        if n == 1 { return "one" }
        if (2...4).contains(n % 10) && !(12...14).contains(n % 100) { return "few" }
        return "many"
    case "he", "iw":
        return n == 1 ? "one" : n == 2 ? "two" : "other"
    case "ja", "ko", "zh":
        return "other"
    case "fa":
        return n == 1 ? "one" : "other"
    case "fr", "pt", "hi":
        return n <= 1 ? "one" : "other"
    default:
        return n == 1 ? "one" : "other"
    }
}

extension Dictionary where Key == String, Value == String {
    /// A counted word: `{base}.{form}` for the count's plural form, else `other`, `many`, then `one`.
    public func counted(_ base: String, _ n: Int) -> String {
        let form = pluralOf(n, Speaking.code)
        let word = [form, "other", "many", "one"].lazy.compactMap { self["\(base).\($0)"] }.first ?? ""
        return word.fill("n", n)
    }
}

/// A formatted runtime length in hours and minutes, joined by the language's conjunction.
public func formatLength(_ words: [String: String], _ minutes: Int) -> String {
    let h = minutes / 60
    let m = minutes % 60
    if h > 0 && m > 0 {
        let hText = words.counted("title.length.hours", h)
        let mText = words.counted("title.length.minutes", m)
        let pattern = words["title.length.both"] ?? "{hours} {minutes}"
        return pattern.replacingOccurrences(of: "{hours}", with: hText).replacingOccurrences(of: "{minutes}", with: mText)
    } else if h > 0 {
        return words.counted("title.length.hours", h)
    } else {
        return words.counted("title.length.minutes", m)
    }
}
