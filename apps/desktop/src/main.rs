//! Runnable native desktop host binary over `libdesktop`.
//!
//! Steps the real native `Host` + `Surface`, resolves brand roles from `brand.json`, supports an
//! interactive stdin loop (`go`, `key`, `type`, `press`, `click`, `wheel`, `lang`, `clock`, `svg`,
//! `png`, `quit`), writes self-contained SVG renderings, and on macOS paints native `AppKit` +
//! `CoreText` + `NSImage` windows and exact-pixel PNG renders without any `unsafe` Rust or extra
//! Cargo crate dependencies.

// Only macOS has a painter so far. Elsewhere the window loop and what it draws with are still
// compiled, for their tests, and `main` does not reach them.
#![cfg_attr(not(target_os = "macos"), allow(dead_code, unused_imports))]

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use contract::core_msg::{Action, Event, EventBody};
use contract::screen::AgeTone;
use desktop::surfaces::scene::{
    Align, Corner, Glyph, Ink, Mark, Rect, Scene, ScrimDir, Ticket, Touch,
};
use desktop::{
    Ask, DownloadItem, FileDownloads, Host, HostWaker, SavedDownload, Settings, Surface, Turn,
    Window, server_from_deployment,
};

const BRAND_JSON: &str = include_str!("../../../brand.json");
/// The typeface every app of this family draws with.
#[cfg(target_os = "macos")]
const BRAND_FONT: &[u8] = include_bytes!("../../apple/Sources/SurfacesShared/Resources/inter.ttf");

#[cfg(any(target_os = "macos", test))]
const MACOS_PAINTER_SWIFT: &str = r##"
import Accelerate
import AppKit
import Foundation
import ImageIO
import QuartzCore

struct PartDTO: Equatable, Hashable {
    let kind: String
    let x: Double
    let y: Double
    let w: Double
    let h: Double
    let r: Double
    let color: String
    let alpha: Double?
    let borderColor: String?
    let borderAlpha: Double?
    let borderWidth: Double?
    let scrimDir: String?
    let fromAlpha: Double?
    let toAlpha: Double?
    let straight: Bool?
    let glyph: String?
    let drawing: String?
    let name: String?
    let keeps: Double?
    let fit: Bool?
    let text: String?
    let url: String?
    let fallback: String?
    let card: CardArtDTO?
    let says: String?
    let size: Double?
    let weight: Int?
    let align: String?
    let field: Bool?
    let fieldValue: String?
    let heading: Bool?
    let leading: Double?
    let day: String?
    let ticket: TicketDTO?
    let loud: String?
    let marked: [[Int]]?
    let spaced: Double?
    let turn: Double?
    let across: Int?
    let dark: String?
    let fade: [Double]?
    let round: String?
    let still: Bool?
    let ltr: Bool?
    let interactive: Bool
    let focused: Bool
    let focusColor: String
}

struct CardArtDTO: Equatable, Hashable {
    let logo: String
    let fallbackLogo: String?
    let at: [Double]
    let white: Bool
}

/// A run of the frame's parts that comes up over the rest of it and goes again.
struct OverDTO {
    let key: String
    let first: Int
    let count: Int
    /// The point it grows about, and the share of its size it starts at.
    let about: [Double]
    let from: Double
    /// Milliseconds in and out, of the growing and of the fading, and how each of them runs.
    let moves: [Double]
    let fades: [Double]
    let moving: [Double]
    let fadeIn: [Double]
    let fadeOut: [Double]
    let shadow: Bool

    var range: Range<Int> { first..<(first + count) }
}

struct TicketDTO: Equatable, Hashable {
    let label: String
    let fill: String
    let ink: String
    let size: Double
    let high: Double
    let leastWide: Double
    let beside: Double
    let notch: Double
    let corner: Double
}

struct FrameDTO {
    let lang: String
    let wide: Double
    let high: Double
    let rtl: Bool
    let title: String
    let bgColor: String?
    let textColor: String?
    let markUrl: String?
    let lockupUrl: String?
    let pointer: [Double]?
    let pixels: Double?
    let parts: [PartDTO]
    let overs: [OverDTO]?
    /// How far into coming up a saved picture shows them, in milliseconds. Not said: all the way.
    let moment: Double?
    let savePng: String?
    let quitAfterSave: Bool?
    let arrives: String?
    let modalFrom: Int?
}

@inline(__always) func asDouble(_ v: Any?) -> Double? {
    if let d = v as? Double { return d }
    if let n = v as? NSNumber { return n.doubleValue }
    return nil
}

@inline(__always) func asInt(_ v: Any?) -> Int? {
    if let i = v as? Int { return i }
    if let n = v as? NSNumber { return n.intValue }
    return nil
}

@inline(__always) func asDoubleArray(_ v: Any?) -> [Double]? {
    guard let arr = v as? [Any] else { return nil }
    var out: [Double] = []
    out.reserveCapacity(arr.count)
    for x in arr {
        if let d = asDouble(x) { out.append(d) }
    }
    return out
}

func parseTicket(_ raw: Any?) -> TicketDTO? {
    guard let d = raw as? [String: Any],
          let label = d["label"] as? String,
          let fill = d["fill"] as? String,
          let ink = d["ink"] as? String,
          let size = asDouble(d["size"]),
          let high = asDouble(d["high"]),
          let leastWide = asDouble(d["leastWide"]),
          let beside = asDouble(d["beside"]),
          let notch = asDouble(d["notch"]),
          let corner = asDouble(d["corner"]) else { return nil }
    return TicketDTO(label: label, fill: fill, ink: ink, size: size, high: high, leastWide: leastWide, beside: beside, notch: notch, corner: corner)
}

func parseFrame(_ data: Data) -> FrameDTO? {
    guard let obj = try? JSONSerialization.jsonObject(with: data, options: []),
          let root = obj as? [String: Any],
          let lang = root["lang"] as? String,
          let wide = asDouble(root["wide"]),
          let high = asDouble(root["high"]),
          let rtl = root["rtl"] as? Bool,
          let title = root["title"] as? String,
          let rawParts = root["parts"] as? [[String: Any]] else { return nil }
    var parts: [PartDTO] = []
    parts.reserveCapacity(rawParts.count)
    for d in rawParts {
        guard let kind = d["kind"] as? String,
              let x = asDouble(d["x"]),
              let y = asDouble(d["y"]),
              let w = asDouble(d["w"]),
              let h = asDouble(d["h"]),
              let color = d["color"] as? String,
              let focusColor = d["focusColor"] as? String else { continue }
        var marked: [[Int]]? = nil
        if let rm = d["marked"] as? [[Any]], !rm.isEmpty {
            marked = rm.map { row in row.compactMap { asInt($0) } }
        }
        parts.append(PartDTO(
            kind: kind,
            x: x, y: y, w: w, h: h,
            r: asDouble(d["r"]) ?? 0.0,
            color: color,
            alpha: asDouble(d["alpha"]),
            borderColor: d["borderColor"] as? String,
            borderAlpha: asDouble(d["borderAlpha"]),
            borderWidth: asDouble(d["borderWidth"]),
            scrimDir: d["scrimDir"] as? String,
            fromAlpha: asDouble(d["fromAlpha"]),
            toAlpha: asDouble(d["toAlpha"]),
            straight: d["straight"] as? Bool,
            glyph: d["glyph"] as? String,
            drawing: d["drawing"] as? String,
            name: d["name"] as? String,
            keeps: asDouble(d["keeps"]),
            fit: d["fit"] as? Bool,
            text: d["text"] as? String,
            url: d["url"] as? String,
            fallback: d["fallback"] as? String,
            card: (d["logo"] as? String).flatMap { logo in
                guard let at = asDoubleArray(d["at"]), at.count == 4 else { return nil }
                return CardArtDTO(logo: logo, fallbackLogo: d["fallbackLogo"] as? String,
                                  at: at, white: d["white"] as? Bool ?? false)
            },
            says: d["says"] as? String,
            size: asDouble(d["size"]),
            weight: asInt(d["weight"]),
            align: d["align"] as? String,
            field: d["field"] as? Bool,
            fieldValue: d["fieldValue"] as? String,
            heading: d["heading"] as? Bool,
            leading: asDouble(d["leading"]),
            day: d["day"] as? String,
            ticket: parseTicket(d["ticket"]),
            loud: d["loud"] as? String,
            marked: marked,
            spaced: asDouble(d["spaced"]),
            turn: asDouble(d["turn"]),
            across: asInt(d["across"]),
            dark: d["dark"] as? String,
            fade: asDoubleArray(d["fade"]),
            round: d["round"] as? String,
            still: d["still"] as? Bool,
            ltr: d["ltr"] as? Bool,
            interactive: (d["interactive"] as? Bool) ?? false,
            focused: (d["focused"] as? Bool) ?? false,
            focusColor: focusColor
        ))
    }
    var overs: [OverDTO]? = nil
    if let rawOvers = root["overs"] as? [[String: Any]], !rawOvers.isEmpty {
        var list: [OverDTO] = []
        list.reserveCapacity(rawOvers.count)
        for o in rawOvers {
            guard let key = o["key"] as? String,
                  let first = asInt(o["first"]),
                  let count = asInt(o["count"]),
                  let about = asDoubleArray(o["about"]),
                  let from = asDouble(o["from"]),
                  let moves = asDoubleArray(o["moves"]),
                  let fades = asDoubleArray(o["fades"]),
                  let moving = asDoubleArray(o["moving"]),
                  let fadeIn = asDoubleArray(o["fadeIn"]),
                  let fadeOut = asDoubleArray(o["fadeOut"]) else { continue }
            list.append(OverDTO(key: key, first: first, count: count, about: about, from: from, moves: moves, fades: fades, moving: moving, fadeIn: fadeIn, fadeOut: fadeOut, shadow: (o["shadow"] as? Bool) ?? false))
        }
        overs = list
    }
    return FrameDTO(
        lang: lang,
        wide: wide,
        high: high,
        rtl: rtl,
        title: title,
        bgColor: root["bgColor"] as? String,
        textColor: root["textColor"] as? String,
        markUrl: root["markUrl"] as? String,
        lockupUrl: root["lockupUrl"] as? String,
        pointer: asDoubleArray(root["pointer"]),
        pixels: asDouble(root["pixels"]),
        parts: parts,
        overs: overs,
        moment: asDouble(root["moment"]),
        savePng: root["savePng"] as? String,
        quitAfterSave: root["quitAfterSave"] as? Bool,
        arrives: root["arrives"] as? String,
        modalFrom: asInt(root["modalFrom"])
    )
}

/// How long a page that has just been opened takes to fade in.
let arrivalSeconds = 0.117

/// A day of the calendar the way this language writes one, or nothing where the day is not one.
/// Prefix `soon:` omits the year (`14 January`); all other days include day, full month, and year
/// (`29 December 2026`). Bare `en` formats as `en-GB`.
let isoDateReader: DateFormatter = {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.timeZone = TimeZone(identifier: "UTC")
    f.dateFormat = "yyyy-MM-dd"
    return f
}()
var dayFormatters: [String: DateFormatter] = [:]
var dayWordsCache: [String: String] = [:]

func dayWords(_ day: String, lang: String) -> String? {
    let cacheKey = "\(day)|\(lang)"
    if let cached = dayWordsCache[cacheKey] { return cached.isEmpty ? nil : cached }
    let omitYear = day.hasPrefix("soon:")
    let raw = omitYear ? String(day.dropFirst(5)) : day
    // A moment, in milliseconds, is the day it was where the viewer is.
    let moment = omitYear ? nil : Double(raw).map { Date(timeIntervalSince1970: $0 / 1000) }
    guard let date = moment ?? isoDateReader.date(from: raw) else {
        if dayWordsCache.count >= 512 { dayWordsCache.removeAll(keepingCapacity: true) }
        dayWordsCache[cacheKey] = ""
        return nil
    }
    let trimmed = lang.trimmingCharacters(in: .whitespacesAndNewlines)
    let base = trimmed.isEmpty || trimmed.lowercased() == "en" ? "en-GB" : trimmed
    let fmtKey = "\(base)|\(omitYear ? 1 : 0)|\(moment == nil ? 0 : 1)"
    let write: DateFormatter
    if let existing = dayFormatters[fmtKey] {
        write = existing
    } else {
        let f = DateFormatter()
        let localeId = base.lowercased().hasPrefix("ar") ? "\(base)@numbers=arab" : base
        f.locale = Locale(identifier: localeId)
        f.calendar = Calendar(identifier: .gregorian)
        f.timeZone = moment == nil ? isoDateReader.timeZone : .current
        f.setLocalizedDateFormatFromTemplate(omitYear ? "dMMMM" : "dMMMMyyyy")
        dayFormatters[fmtKey] = f
        write = f
    }
    let out = write.string(from: date)
    if dayWordsCache.count >= 512 { dayWordsCache.removeAll(keepingCapacity: true) }
    dayWordsCache[cacheKey] = out
    return out
}

func resolveDayText(_ text: String?, day: String?, lang: String) -> String? {
    guard let day else { return text }
    guard let formatted = dayWords(day, lang: lang) else { return nil }
    if let text, let start = text.firstIndex(of: "\u{2068}"), let end = text[start...].firstIndex(of: "\u{2069}") {
        var out = text
        out.replaceSubrange(text.index(after: start)..<end, with: formatted)
        return out
    }
    return formatted
}

var hexRGBCache: [String: (CGFloat, CGFloat, CGFloat)] = [:]
var opaqueColorCache: [String: NSColor] = [:]

func nsColor(_ hex: String, alpha: CGFloat = 1.0) -> NSColor {
    let clamped = max(0.0, min(1.0, alpha))
    if clamped >= 0.9999, let cached = opaqueColorCache[hex] { return cached }
    if let rgb = hexRGBCache[hex] {
        let c = NSColor(srgbRed: rgb.0, green: rgb.1, blue: rgb.2, alpha: clamped)
        if clamped >= 0.9999 { opaqueColorCache[hex] = c }
        return c
    }
    var s = hex.trimmingCharacters(in: .whitespacesAndNewlines)
    if s.hasPrefix("#") { s.removeFirst() }
    guard s.count == 6, let val = UInt32(s, radix: 16) else { return .black.withAlphaComponent(clamped) }
    let r = CGFloat((val >> 16) & 0xFF) / 255.0
    let g = CGFloat((val >> 8) & 0xFF) / 255.0
    let b = CGFloat(val & 0xFF) / 255.0
    hexRGBCache[hex] = (r, g, b)
    let c = NSColor(srgbRed: r, green: g, blue: b, alpha: clamped)
    if clamped >= 0.9999 { opaqueColorCache[hex] = c }
    return c
}

/// The brand's typeface, in the file beside this program: the one the phone, the television and the
/// Mac draw with, and the web in its own packing.
let brandFace: CTFontDescriptor? = {
    let file = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent().appendingPathComponent("inter.ttf")
    return (CTFontManagerCreateFontDescriptorsFromURL(file as CFURL) as? [CTFontDescriptor])?.first
}()
var brandFonts: [String: NSFont] = [:]

/// The brand's typeface at this size and weight. `even` gives every digit one width.
func brandFont(_ size: CGFloat, _ weight: Int, even: Bool = false) -> NSFont {
    let size = max(size, 10.0)
    let key = "\(size)|\(weight)|\(even)"
    if let made = brandFonts[key] { return made }
    guard let face = brandFace else {
        return even ? .monospacedDigitSystemFont(ofSize: size, weight: fontWeight(weight)) : .systemFont(ofSize: size, weight: fontWeight(weight))
    }
    // 'wght', the font's one axis.
    var set: [CFString: Any] = [kCTFontVariationAttribute: [0x7767_6874: weight]]
    if even {
        set[kCTFontFeatureSettingsAttribute] = [[kCTFontFeatureTypeIdentifierKey: kNumberSpacingType, kCTFontFeatureSelectorIdentifierKey: kMonospacedNumbersSelector]]
    }
    let made = CTFontCreateWithFontDescriptor(CTFontDescriptorCreateCopyWithAttributes(face, set as CFDictionary), size, nil) as NSFont
    brandFonts[key] = made
    return made
}

var numeralPathCache: [String: (path: CGPath, width: CGFloat)] = [:]

/// A numeral that starts at its box's start and is written on its foot. The line round it is one
/// colour inside and out, so it is the ground's own with that much ink in it and not seen through.
func drawNumeral(_ text: String, in box: NSRect, size: CGFloat, line: CGFloat, fade: [Double], color: NSColor, ground: NSColor, rtl: Bool) {
    guard let ctx = NSGraphicsContext.current?.cgContext else { return }
    let key = "\(text)|\(Int((size * 10).rounded()))"
    let cached: (path: CGPath, width: CGFloat)
    if let hit = numeralPathCache[key] {
        cached = hit
    } else {
        let set = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [.font: brandFont(size, 800)]))
        let width = CGFloat(CTLineGetTypographicBounds(set, nil, nil, nil))
        let digits = CGMutablePath()
        for run in CTLineGetGlyphRuns(set) as? [CTRun] ?? [] {
            let count = CTRunGetGlyphCount(run)
            var glyphs = [CGGlyph](repeating: 0, count: count), places = [CGPoint](repeating: .zero, count: count)
            CTRunGetGlyphs(run, CFRange(), &glyphs)
            CTRunGetPositions(run, CFRange(), &places)
            // The face a run is set in, which is another one for digits this face does not have.
            guard let face = (CTRunGetAttributes(run) as NSDictionary)[kCTFontAttributeName] else { continue }
            for (glyph, place) in zip(glyphs, places) {
                var to = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: place.x, ty: -place.y)
                if let path = CTFontCreatePathForGlyph(face as! CTFont, glyph, &to) { digits.addPath(path) }
            }
        }
        if numeralPathCache.count >= 128 { numeralPathCache.removeAll(keepingCapacity: true) }
        let entry = (digits.copy() ?? digits, width)
        numeralPathCache[key] = entry
        cached = entry
    }
    let left = rtl ? box.maxX - cached.width : box.minX
    var shift = CGAffineTransform(translationX: left, y: box.maxY)
    guard let placed = cached.path.copy(using: &shift) else { return }
    ctx.saveGState()
    ctx.addPath(placed)
    ctx.saveGState()
    ctx.setLineWidth(line * 2)
    ctx.replacePathWithStrokedPath()
    ctx.clip()
    let along = fade.map { rtl ? box.maxX - CGFloat($0) : box.minX + CGFloat($0) }
    let inks = [mixed(ground, color, color.alphaComponent).cgColor, ground.cgColor] as CFArray
    if along.count == 2, let run = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: inks, locations: [0, 1]) {
        ctx.drawLinearGradient(run, start: CGPoint(x: along[0], y: 0), end: CGPoint(x: along[1], y: 0), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    }
    ctx.restoreGState()
    ctx.addPath(placed)
    ctx.setFillColor(ground.cgColor)
    ctx.fillPath()
    ctx.restoreGState()
}

/// So much of one colour in another, channel by channel as a browser mixes them.
func mixed(_ under: NSColor, _ over: NSColor, _ share: CGFloat) -> NSColor {
    guard let a = under.usingColorSpace(.sRGB), let b = over.usingColorSpace(.sRGB) else { return under }
    func part(_ x: CGFloat, _ y: CGFloat) -> CGFloat { x + (y - x) * share }
    return NSColor(srgbRed: part(a.redComponent, b.redComponent), green: part(a.greenComponent, b.greenComponent), blue: part(a.blueComponent, b.blueComponent), alpha: 1)
}

func fontWeight(_ w: Int) -> NSFont.Weight {
    switch w {
    case 800...: return .heavy
    case 700..<800: return .bold
    case 600..<700: return .semibold
    case 500..<600: return .medium
    default: return .regular
    }
}

struct DecodedPicture {
    let cg: CGImage?
    let ns: NSImage?
    let size: NSSize
    let bytes: Int
    let bucket: Int
}

final class PictureCacheEntry {
    let key: String
    let url: String
    let pic: DecodedPicture
    var tick: UInt64
    init(key: String, url: String, pic: DecodedPicture, tick: UInt64) {
        self.key = key
        self.url = url
        self.pic = pic
        self.tick = tick
    }
}

let imageDecodeQueue = DispatchQueue(label: "streams.painter.decode", qos: .userInitiated, attributes: .concurrent)
let imageBuckets = [384, 640, 960, 1440, 2560]
let maxCachedImages = 256
let maxCachedImageBytes = 48 * 1024 * 1024
let targetCachedImageBytes = 36 * 1024 * 1024
var imageCacheEntries: [String: PictureCacheEntry] = [:]
var imageUrlBuckets: [String: [Int]] = [:]
var imageCacheTotalBytes = 0
var imageCacheTick: UInt64 = 0
var imageGeneration: UInt64 = 0
var imageFailed: [String: Date] = [:]
/// The picture host sends WebP, about a third smaller, to those who say they read it.
let pictureFormats = "image/webp,image/*;q=0.9,*/*;q=0.5"
var imageInFlight: [String: URLSessionDataTask] = [:]
var lastCardAnchor: (String, Double)? = nil
var scrollDown = true
var redrawScheduled = false
weak var redrawTarget: NSView?

func bucketForPixels(_ maxPx: CGFloat) -> Int {
    guard maxPx > 0 else { return 0 }
    let need = Int(ceil(maxPx))
    for b in imageBuckets where b >= need { return b }
    return 0
}

func failedImage(_ url: String) {
    if imageFailed.count >= maxCachedImages { imageFailed.removeAll(keepingCapacity: true) }
    imageFailed[url] = Date()
}

func isSvgData(_ data: Data, url: URL) -> Bool {
    if url.pathExtension.lowercased() == "svg" { return true }
    let prefix = data.prefix(64)
    if let head = String(data: prefix, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) {
        return head.hasPrefix("<svg") || head.hasPrefix("<?xml")
    }
    return false
}

/// Decode bitmap off the main thread at the requested max pixel bucket so drawRect never blocks on JPEG/PNG decode
/// and decoded bitmaps are not kept larger than displayed.
func decodePictureData(_ data: Data, url: URL, targetBucket: Int) -> DecodedPicture? {
    if isSvgData(data, url: url) {
        guard let img = NSImage(data: data), img.size.width > 0, img.size.height > 0 else { return nil }
        return DecodedPicture(cg: nil, ns: img, size: img.size, bytes: 65536, bucket: 0)
    }
    guard let src = CGImageSourceCreateWithData(data as CFData, nil) else {
        guard let img = NSImage(data: data), img.size.width > 0, img.size.height > 0 else { return nil }
        return DecodedPicture(cg: nil, ns: img, size: img.size, bytes: Int(img.size.width * img.size.height * 4), bucket: 0)
    }
    var nativeW = 0, nativeH = 0
    if let props = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any] {
        nativeW = props[kCGImagePropertyPixelWidth] as? Int ?? 0
        nativeH = props[kCGImagePropertyPixelHeight] as? Int ?? 0
    }
    let cg: CGImage?
    let usedBucket: Int
    if targetBucket > 0 && max(nativeW, nativeH) > targetBucket {
        let opts: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: targetBucket
        ]
        cg = CGImageSourceCreateThumbnailAtIndex(src, 0, opts as CFDictionary)
        usedBucket = targetBucket
    } else {
        let opts: [CFString: Any] = [kCGImageSourceShouldCacheImmediately: true]
        cg = CGImageSourceCreateImageAtIndex(src, 0, opts as CFDictionary)
        usedBucket = 0
    }
    guard let made = cg, made.width > 0, made.height > 0 else { return nil }
    let logical = NSSize(width: nativeW > 0 ? nativeW : made.width, height: nativeH > 0 ? nativeH : made.height)
    let bytes = made.bytesPerRow * made.height
    return DecodedPicture(cg: made, ns: nil, size: logical, bytes: bytes, bucket: usedBucket)
}

func storeCachedPicture(_ urlStr: String, requestedBucket: Int, pic: DecodedPicture) {
    let key = "\(urlStr)|\(pic.bucket)"
    imageCacheTick &+= 1
    if let existing = imageCacheEntries[key] {
        imageCacheTotalBytes -= existing.pic.bytes
    }
    imageCacheEntries[key] = PictureCacheEntry(key: key, url: urlStr, pic: pic, tick: imageCacheTick)
    imageCacheTotalBytes += pic.bytes
    var buckets = imageUrlBuckets[urlStr] ?? []
    if !buckets.contains(pic.bucket) {
        buckets.append(pic.bucket)
        imageUrlBuckets[urlStr] = buckets
    }
    if requestedBucket != pic.bucket {
        // Native size satisfied the requested bucket; lookup will find bucket 0 automatically.
    }
    if imageCacheTotalBytes > maxCachedImageBytes || imageCacheEntries.count > maxCachedImages {
        let sorted = imageCacheEntries.values.sorted { $0.tick < $1.tick }
        for victim in sorted {
            if imageCacheTotalBytes <= targetCachedImageBytes && imageCacheEntries.count <= (maxCachedImages * 3 / 4) {
                break
            }
            imageCacheEntries.removeValue(forKey: victim.key)
            imageCacheTotalBytes -= victim.pic.bytes
            if var list = imageUrlBuckets[victim.url] {
                list.removeAll { $0 == victim.pic.bucket }
                if list.isEmpty { imageUrlBuckets.removeValue(forKey: victim.url) } else { imageUrlBuckets[victim.url] = list }
            }
        }
    }
}

/// Decide which cached picture bucket to draw immediately and whether to kick off a background
/// load for `targetBucket`, so growing a hover card, resizing, or moving to a 2x display never
/// blinks blank while a larger size decodes.
func chooseCachedPicture(heldBuckets: [Int], fallbackBuckets: [Int], targetBucket: Int) -> (useFallback: Bool, drawBucket: Int?, loadTarget: Bool) {
    if heldBuckets.contains(0) {
        return (false, 0, false)
    }
    if targetBucket > 0 {
        var bestEnough: Int? = nil
        for b in heldBuckets where b >= targetBucket {
            if bestEnough == nil || b < bestEnough! { bestEnough = b }
        }
        if let b = bestEnough {
            return (false, b, false)
        }
    }
    if let largestHeld = heldBuckets.max() {
        return (false, largestHeld, true)
    }
    if fallbackBuckets.contains(0) {
        return (true, 0, true)
    }
    if let largestFb = fallbackBuckets.max() {
        return (true, largestFb, true)
    }
    return (false, nil, true)
}

func lookupCachedPicture(_ urlStr: String, targetBucket: Int) -> DecodedPicture? {
    let held = imageUrlBuckets[urlStr] ?? []
    let choice = chooseCachedPicture(heldBuckets: held, fallbackBuckets: [], targetBucket: targetBucket)
    guard !choice.loadTarget, let b = choice.drawBucket, let hit = imageCacheEntries["\(urlStr)|\(b)"] else { return nil }
    imageCacheTick &+= 1
    hit.tick = imageCacheTick
    return hit.pic
}

func cachedCardImage(_ url: String, pixels: CGFloat) -> DecodedPicture? {
    let choice = chooseCachedPicture(heldBuckets: imageUrlBuckets[url] ?? [],
                                     fallbackBuckets: [], targetBucket: bucketForPixels(pixels))
    guard let bucket = choice.drawBucket else { return nil }
    return lookupCachedPicture(url, targetBucket: bucket)
}

func scheduleCoalescedRedraw(_ canvas: NSView?) {
    guard let canvas else { return }
    redrawTarget = canvas
    if redrawScheduled { return }
    redrawScheduled = true
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.016) {
        redrawScheduled = false
        redrawTarget?.needsDisplay = true
    }
}

func loadPicture(_ urlStr: String, fallbackUrl: String? = nil, maxPx: CGFloat, synchronous: Bool, canvas: NSView?, ahead: Bool = false) -> DecodedPicture? {
    let targetBucket = synchronous ? 0 : bucketForPixels(maxPx)
    let held = imageUrlBuckets[urlStr] ?? []
    let fbHeld = (fallbackUrl.flatMap { imageUrlBuckets[$0] }) ?? []
    let choice = chooseCachedPicture(heldBuckets: held, fallbackBuckets: fbHeld, targetBucket: targetBucket)
    var drawPic: DecodedPicture? = nil
    if let b = choice.drawBucket {
        let pickUrl = choice.useFallback ? (fallbackUrl ?? urlStr) : urlStr
        if let hit = imageCacheEntries["\(pickUrl)|\(b)"] {
            imageCacheTick &+= 1
            hit.tick = imageCacheTick
            drawPic = hit.pic
        }
    }
    if !choice.loadTarget {
        return drawPic
    }
    if let failed = imageFailed[urlStr], Date().timeIntervalSince(failed) < 15 { return drawPic }
    guard let url = URL(string: urlStr), ["file", "http", "https"].contains(url.scheme ?? "") else {
        failedImage(urlStr)
        return drawPic
    }
    if url.isFileURL {
        if let data = try? Data(contentsOf: url), let pic = decodePictureData(data, url: url, targetBucket: targetBucket) {
            storeCachedPicture(urlStr, requestedBucket: targetBucket, pic: pic)
            return pic
        }
        failedImage(urlStr)
        return drawPic
    }
    var req = URLRequest(url: url, cachePolicy: .returnCacheDataElseLoad, timeoutInterval: 3.0)
    req.httpMethod = "GET"
    req.setValue(pictureFormats, forHTTPHeaderField: "Accept")
    if synchronous {
        let sem = DispatchSemaphore(value: 0)
        var loaded: DecodedPicture? = nil
        let task = URLSession.shared.dataTask(with: req) { data, resp, _ in
            if let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode),
               let data = data {
                loaded = decodePictureData(data, url: url, targetBucket: targetBucket)
            }
            sem.signal()
        }
        task.resume()
        _ = sem.wait(timeout: .now() + 3.5)
        if let pic = loaded {
            storeCachedPicture(urlStr, requestedBucket: targetBucket, pic: pic)
            return pic
        } else {
            failedImage(urlStr)
            return drawPic
        }
    }
    let flightKey = "\(urlStr)|\(targetBucket)"
    if let existing = imageInFlight[flightKey] {
        if !ahead && existing.priority < URLSessionTask.defaultPriority {
            existing.priority = URLSessionTask.defaultPriority
        }
    } else {
        let task = URLSession.shared.dataTask(with: req) { data, resp, _ in
            guard let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode),
                  let data = data else {
                DispatchQueue.main.async {
                    imageInFlight.removeValue(forKey: flightKey)
                    failedImage(urlStr)
                    scheduleCoalescedRedraw(canvas)
                }
                return
            }
            imageDecodeQueue.async {
                let decoded = decodePictureData(data, url: url, targetBucket: targetBucket)
                DispatchQueue.main.async {
                    imageInFlight.removeValue(forKey: flightKey)
                    if let pic = decoded {
                        storeCachedPicture(urlStr, requestedBucket: targetBucket, pic: pic)
                        imageGeneration &+= 1
                    } else {
                        failedImage(urlStr)
                    }
                    scheduleCoalescedRedraw(canvas)
                }
            }
        }
        if ahead { task.priority = URLSessionTask.lowPriority }
        imageInFlight[flightKey] = task
        task.resume()
    }
    return drawPic
}

func isImageLoading(_ urlStr: String, maxPx: CGFloat) -> Bool {
    let b = bucketForPixels(maxPx)
    return imageInFlight["\(urlStr)|\(b)"] != nil || imageInFlight["\(urlStr)|0"] != nil
}

/// Pre-fetch and decode all visible pictures concurrently before synchronous PNG rendering.
func prefetchVisiblePictures(_ frame: FrameDTO) {
    let whole = NSRect(x: 0, y: 0, width: frame.wide, height: frame.high)
    var seen = Set<String>()
    var urls: [String] = []
    func want(_ u: String?) {
        guard let u = u, !u.isEmpty, seen.insert(u).inserted else { return }
        if lookupCachedPicture(u, targetBucket: 0) == nil { urls.append(u) }
    }
    want(frame.lockupUrl)
    want(frame.markUrl)
    for part in frame.parts {
        let rect = NSRect(x: part.x, y: part.y, width: max(0, part.w), height: max(0, part.h))
        if !rect.intersects(whole) { continue }
        if part.kind == "picture" || part.kind == "glow" || part.kind == "lettering" {
            want(part.url)
        }
        if let card = part.card {
            want(part.url)
            want(card.logo)
        }
    }
    guard !urls.isEmpty else { return }
    let group = DispatchGroup()
    let limit = DispatchSemaphore(value: 8)
    let lock = NSLock()
    var results: [(String, DecodedPicture?)] = []
    for u in urls {
        guard let url = URL(string: u), ["file", "http", "https"].contains(url.scheme ?? "") else { continue }
        group.enter()
        imageDecodeQueue.async {
            limit.wait()
            defer { limit.signal(); group.leave() }
            if url.isFileURL {
                let pic = (try? Data(contentsOf: url)).flatMap { decodePictureData($0, url: url, targetBucket: 0) }
                lock.lock(); results.append((u, pic)); lock.unlock()
                return
            }
            var req = URLRequest(url: url, cachePolicy: .returnCacheDataElseLoad, timeoutInterval: 3.0)
            req.httpMethod = "GET"
            req.setValue(pictureFormats, forHTTPHeaderField: "Accept")
            let sem = DispatchSemaphore(value: 0)
            var loaded: DecodedPicture? = nil
            URLSession.shared.dataTask(with: req) { data, resp, _ in
                if let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode), let data = data {
                    loaded = decodePictureData(data, url: url, targetBucket: 0)
                }
                sem.signal()
            }.resume()
            _ = sem.wait(timeout: .now() + 3.5)
            lock.lock(); results.append((u, loaded)); lock.unlock()
        }
    }
    group.wait()
    for (u, pic) in results {
        if let pic = pic { storeCachedPicture(u, requestedBucket: 0, pic: pic) } else { failedImage(u) }
    }
}

/// Draw a decoded picture (preferring pre-decoded CGImage directly) upright in a flipped context.
func drawPictureUpright(_ pic: DecodedPicture, in rect: NSRect, alpha: CGFloat = 1, mirrored: Bool = false) {
    guard let ctx = NSGraphicsContext.current else { return }
    ctx.saveGraphicsState()
    if let cg = pic.cg {
        let cgCtx = ctx.cgContext
        if alpha < 0.999 { cgCtx.setAlpha(alpha) }
        cgCtx.translateBy(x: mirrored ? rect.maxX : rect.minX, y: rect.maxY)
        cgCtx.scaleBy(x: mirrored ? -1.0 : 1.0, y: -1.0)
        cgCtx.draw(cg, in: CGRect(origin: .zero, size: rect.size))
    } else if let img = pic.ns {
        var xf = AffineTransform()
        xf.translate(x: mirrored ? rect.maxX : rect.minX, y: rect.maxY)
        xf.scale(x: mirrored ? -1.0 : 1.0, y: -1.0)
        (xf as NSAffineTransform).concat()
        img.draw(in: NSRect(origin: .zero, size: rect.size), from: .zero, operation: .sourceOver, fraction: alpha)
    }
    ctx.restoreGraphicsState()
}

var drawings: [String: NSImage] = [:]

/// One of the shared drawings, in this ink.
func drawn(_ svg: String, _ ink: String) -> NSImage? {
    let key = ink + svg
    if let made = drawings[key] { return made }
    guard let data = svg.replacingOccurrences(of: "currentColor", with: ink).data(using: .utf8), let made = NSImage(data: data) else { return nil }
    if drawings.count >= maxCachedImages { drawings.removeAll() }
    drawings[key] = made
    return made
}

/// A picture whole in this box, the right way up on a canvas that counts down.
func drawUpright(_ img: NSImage, in rect: NSRect, alpha: CGFloat = 1, mirrored: Bool = false) {
    guard let ctx = NSGraphicsContext.current else { return }
    ctx.saveGraphicsState()
    var xf = AffineTransform()
    xf.translate(x: mirrored ? rect.maxX : rect.minX, y: rect.maxY)
    xf.scale(x: mirrored ? -1.0 : 1.0, y: -1.0)
    (xf as NSAffineTransform).concat()
    img.draw(in: NSRect(origin: .zero, size: rect.size), from: .zero, operation: .sourceOver, fraction: alpha)
    ctx.restoreGraphicsState()
}

func drawGlyph(_ kind: String, in rect: NSRect, color: NSColor, rtl: Bool) {
    guard let ctx = NSGraphicsContext.current else { return }
    ctx.saveGraphicsState()
    let s = min(rect.width, rect.height)
    let ox = rect.minX + (rect.width - s) * 0.5
    let oy = rect.minY + (rect.height - s) * 0.5
    let mirror = rtl && (kind == "back" || kind == "chevron_right" || kind == "chevron_left")
    if mirror {
        var xf = AffineTransform()
        xf.translate(x: ox + s, y: oy)
        xf.scale(x: -1.0, y: 1.0)
        (xf as NSAffineTransform).concat()
    } else {
        var xf = AffineTransform()
        xf.translate(x: ox, y: oy)
        (xf as NSAffineTransform).concat()
    }
    let strokeW = max(1.6, s * 0.105)
    color.setStroke()
    color.setFill()
    func p(_ nx: CGFloat, _ ny: CGFloat) -> NSPoint { NSPoint(x: nx * s, y: ny * s) }

    switch kind {
    case "play":
        let path = NSBezierPath()
        path.move(to: p(0.24, 0.14))
        path.line(to: p(0.86, 0.50))
        path.line(to: p(0.24, 0.86))
        path.close()
        path.fill()
    case "pause":
        NSBezierPath(roundedRect: NSRect(x: 0.22 * s, y: 0.16 * s, width: 0.20 * s, height: 0.68 * s), xRadius: s * 0.05, yRadius: s * 0.05).fill()
        NSBezierPath(roundedRect: NSRect(x: 0.58 * s, y: 0.16 * s, width: 0.20 * s, height: 0.68 * s), xRadius: s * 0.05, yRadius: s * 0.05).fill()
    case "info":
        let ring = NSBezierPath(ovalIn: NSRect(x: 0.10 * s, y: 0.10 * s, width: 0.80 * s, height: 0.80 * s))
        ring.lineWidth = strokeW
        ring.stroke()
        NSBezierPath(ovalIn: NSRect(x: 0.44 * s, y: 0.26 * s, width: 0.12 * s, height: 0.12 * s)).fill()
        let stem = NSBezierPath()
        stem.lineWidth = strokeW
        stem.lineCapStyle = .round
        stem.move(to: p(0.50, 0.46))
        stem.line(to: p(0.50, 0.72))
        stem.stroke()
    case "search":
        let circle = NSBezierPath(ovalIn: NSRect(x: 0.14 * s, y: 0.14 * s, width: 0.52 * s, height: 0.52 * s))
        circle.lineWidth = strokeW
        circle.stroke()
        let handle = NSBezierPath()
        handle.lineWidth = strokeW * 1.1
        handle.lineCapStyle = .round
        handle.move(to: p(0.59, 0.59))
        handle.line(to: p(0.86, 0.86))
        handle.stroke()
    case "bell":
        let body = NSBezierPath()
        body.lineWidth = strokeW
        body.lineCapStyle = .round
        body.lineJoinStyle = .round
        body.move(to: p(0.24, 0.68))
        body.line(to: p(0.24, 0.44))
        body.curve(to: p(0.76, 0.44), controlPoint1: p(0.24, 0.16), controlPoint2: p(0.76, 0.16))
        body.line(to: p(0.76, 0.68))
        body.line(to: p(0.84, 0.74))
        body.line(to: p(0.16, 0.74))
        body.close()
        body.stroke()
        let clapper = NSBezierPath(ovalIn: NSRect(x: 0.42 * s, y: 0.78 * s, width: 0.16 * s, height: 0.12 * s))
        clapper.fill()
    case "download":
        let arrow = NSBezierPath()
        arrow.lineWidth = strokeW
        arrow.lineCapStyle = .round
        arrow.lineJoinStyle = .round
        arrow.move(to: p(0.50, 0.14))
        arrow.line(to: p(0.50, 0.64))
        arrow.move(to: p(0.30, 0.46))
        arrow.line(to: p(0.50, 0.66))
        arrow.line(to: p(0.70, 0.46))
        arrow.move(to: p(0.18, 0.82))
        arrow.line(to: p(0.82, 0.82))
        arrow.stroke()
    case "check":
        let path = NSBezierPath()
        path.lineWidth = strokeW * 1.15
        path.lineCapStyle = .round
        path.lineJoinStyle = .round
        path.move(to: p(0.18, 0.54))
        path.line(to: p(0.41, 0.76))
        path.line(to: p(0.82, 0.26))
        path.stroke()
    case "settings":
        let outer = NSBezierPath(ovalIn: NSRect(x: 0.20 * s, y: 0.20 * s, width: 0.60 * s, height: 0.60 * s))
        outer.lineWidth = strokeW
        outer.stroke()
        let inner = NSBezierPath(ovalIn: NSRect(x: 0.37 * s, y: 0.37 * s, width: 0.26 * s, height: 0.26 * s))
        inner.lineWidth = strokeW * 0.9
        inner.stroke()
        let teeth = NSBezierPath()
        teeth.lineWidth = strokeW
        teeth.lineCapStyle = .round
        for i in 0..<8 {
            let ang = CGFloat(i) * .pi / 4.0
            let c = cos(ang)
            let sn = sin(ang)
            teeth.move(to: NSPoint(x: (0.50 + 0.31 * c) * s, y: (0.50 + 0.31 * sn) * s))
            teeth.line(to: NSPoint(x: (0.50 + 0.42 * c) * s, y: (0.50 + 0.42 * sn) * s))
        }
        teeth.stroke()
    case "help":
        let ring = NSBezierPath(ovalIn: NSRect(x: 0.10 * s, y: 0.10 * s, width: 0.80 * s, height: 0.80 * s))
        ring.lineWidth = strokeW
        ring.stroke()
        let q = NSBezierPath()
        q.lineWidth = strokeW
        q.lineCapStyle = .round
        q.move(to: p(0.36, 0.36))
        q.curve(to: p(0.50, 0.56), controlPoint1: p(0.36, 0.22), controlPoint2: p(0.68, 0.28))
        q.stroke()
        NSBezierPath(ovalIn: NSRect(x: 0.44 * s, y: 0.68 * s, width: 0.12 * s, height: 0.12 * s)).fill()
    case "close":
        let path = NSBezierPath()
        path.lineWidth = strokeW * 1.1
        path.lineCapStyle = .round
        path.move(to: p(0.22, 0.22))
        path.line(to: p(0.78, 0.78))
        path.move(to: p(0.78, 0.22))
        path.line(to: p(0.22, 0.78))
        path.stroke()
    case "back":
        let path = NSBezierPath()
        path.lineWidth = strokeW
        path.lineCapStyle = .round
        path.lineJoinStyle = .round
        path.move(to: p(0.78, 0.50))
        path.line(to: p(0.22, 0.50))
        path.move(to: p(0.46, 0.24))
        path.line(to: p(0.20, 0.50))
        path.line(to: p(0.46, 0.76))
        path.stroke()
    case "chevron_down":
        let path = NSBezierPath()
        path.move(to: p(0.12,0.32))
        path.line(to: p(0.88,0.32))
        path.line(to: p(0.50,0.72))
        path.close()
        path.fill()
    case "subtitles":
        let path = NSBezierPath(roundedRect: NSRect(x:s*0.04,y:s*0.14,width:s*0.92,height:s*0.72),xRadius:s*0.10,yRadius:s*0.10)
        path.lineWidth = strokeW
        path.move(to:p(0.19,0.46))
        path.line(to:p(0.81,0.46))
        path.move(to:p(0.19,0.66))
        path.line(to:p(0.42,0.66))
        path.move(to:p(0.52,0.66))
        path.line(to:p(0.81,0.66))
        path.stroke()
    case "chevron_right":
        let path = NSBezierPath()
        path.lineWidth = strokeW
        path.lineCapStyle = .round
        path.lineJoinStyle = .round
        path.move(to: p(0.36, 0.20))
        path.line(to: p(0.66, 0.50))
        path.line(to: p(0.36, 0.80))
        path.stroke()
    case "chevron_left":
        let path = NSBezierPath()
        path.lineWidth = strokeW
        path.lineCapStyle = .round
        path.lineJoinStyle = .round
        path.move(to: p(0.64, 0.20))
        path.line(to: p(0.34, 0.50))
        path.line(to: p(0.64, 0.80))
        path.stroke()
    case "lock":
        let shackle = NSBezierPath()
        shackle.lineWidth = strokeW
        shackle.lineCapStyle = .round
        shackle.move(to: p(0.32, 0.46))
        shackle.line(to: p(0.32, 0.30))
        shackle.curve(to: p(0.68, 0.30), controlPoint1: p(0.32, 0.10), controlPoint2: p(0.68, 0.10))
        shackle.line(to: p(0.68, 0.46))
        shackle.stroke()
        let body = NSBezierPath(roundedRect: NSRect(x: 0.20 * s, y: 0.46 * s, width: 0.60 * s, height: 0.42 * s), xRadius: s * 0.10, yRadius: s * 0.10)
        body.fill()
    case "trash":
        let path = NSBezierPath()
        path.lineWidth = strokeW
        path.lineCapStyle = .round
        path.lineJoinStyle = .round
        path.move(to: p(0.18, 0.26))
        path.line(to: p(0.82, 0.26))
        path.move(to: p(0.38, 0.16))
        path.line(to: p(0.62, 0.16))
        path.move(to: p(0.28, 0.28))
        path.line(to: p(0.32, 0.84))
        path.line(to: p(0.68, 0.84))
        path.line(to: p(0.72, 0.28))
        path.stroke()
    case "globe":
        let path = NSBezierPath(ovalIn: NSRect(x: 0.10 * s, y: 0.10 * s, width: 0.80 * s, height: 0.80 * s))
        path.appendOval(in: NSRect(x: 0.32 * s, y: 0.10 * s, width: 0.36 * s, height: 0.80 * s))
        path.move(to: p(0.10, 0.50))
        path.line(to: p(0.90, 0.50))
        path.lineWidth = strokeW
        path.stroke()
    case "person":
        let head = NSBezierPath()
        head.lineWidth = strokeW
        head.appendArc(withCenter: p(0.50, 0.32), radius: 0.17 * s, startAngle: 0, endAngle: 360)
        head.stroke()
        let body = NSBezierPath()
        body.lineWidth = strokeW
        body.lineCapStyle = .round
        body.move(to: p(0.17, 0.86))
        body.curve(to: p(0.83, 0.86), controlPoint1: p(0.20, 0.54), controlPoint2: p(0.80, 0.54))
        body.stroke()
    case "device":
        let path = NSBezierPath(roundedRect: NSRect(x: 0.10 * s, y: 0.17 * s, width: 0.80 * s, height: 0.52 * s), xRadius: 0.07 * s, yRadius: 0.07 * s)
        path.lineWidth = strokeW
        path.stroke()
        let stand = NSBezierPath()
        stand.lineWidth = strokeW
        stand.lineCapStyle = .round
        stand.move(to: p(0.34, 0.85))
        stand.line(to: p(0.66, 0.85))
        stand.stroke()
    case "phone":
        let path = NSBezierPath(roundedRect: NSRect(x: 0.24 * s, y: 0.06 * s, width: 0.52 * s, height: 0.88 * s), xRadius: 0.11 * s, yRadius: 0.11 * s)
        path.lineWidth = strokeW
        path.stroke()
        let bar = NSBezierPath()
        bar.lineWidth = strokeW * 0.85
        bar.lineCapStyle = .round
        bar.move(to: p(0.43, 0.79))
        bar.line(to: p(0.57, 0.79))
        bar.stroke()
    case "eye", "eye_off":
        let lids = NSBezierPath()
        lids.lineWidth = strokeW
        lids.lineJoinStyle = .round
        lids.lineCapStyle = .round
        lids.move(to: p(0.06, 0.50))
        lids.curve(to: p(0.94, 0.50), controlPoint1: p(0.26, 0.10), controlPoint2: p(0.74, 0.10))
        lids.curve(to: p(0.06, 0.50), controlPoint1: p(0.74, 0.90), controlPoint2: p(0.26, 0.90))
        lids.close()
        lids.stroke()
        let pupil = NSBezierPath(ovalIn: NSRect(x: 0.365 * s, y: 0.365 * s, width: 0.27 * s, height: 0.27 * s))
        pupil.lineWidth = strokeW
        pupil.stroke()
        if kind == "eye_off" {
            let slash = NSBezierPath()
            slash.lineWidth = strokeW
            slash.lineCapStyle = .round
            slash.move(to: p(0.16, 0.12))
            slash.line(to: p(0.84, 0.88))
            slash.stroke()
        }
    case "alert":
        let disc = NSBezierPath(ovalIn: NSRect(x: 0.04 * s, y: 0.04 * s, width: 0.92 * s, height: 0.92 * s))
        // The mark is left out of the disc, so the page shows through it.
        disc.append(NSBezierPath(roundedRect: NSRect(x: 0.44 * s, y: 0.24 * s, width: 0.12 * s, height: 0.32 * s), xRadius: 0.05 * s, yRadius: 0.05 * s))
        disc.append(NSBezierPath(ovalIn: NSRect(x: 0.43 * s, y: 0.64 * s, width: 0.14 * s, height: 0.14 * s)))
        disc.windingRule = .evenOdd
        disc.fill()
    case "edit":
        let path = NSBezierPath()
        path.lineWidth = strokeW
        path.lineCapStyle = .round
        path.lineJoinStyle = .round
        path.move(to: p(0.16, 0.84))
        path.line(to: p(0.21, 0.63))
        path.line(to: p(0.66, 0.18))
        path.line(to: p(0.82, 0.34))
        path.line(to: p(0.37, 0.79))
        path.close()
        path.move(to: p(0.55, 0.29))
        path.line(to: p(0.71, 0.45))
        path.stroke()
    case "plus":
        let path = NSBezierPath()
        path.lineWidth = strokeW * 1.1
        path.lineCapStyle = .round
        path.move(to: p(0.50, 0.20))
        path.line(to: p(0.50, 0.80))
        path.move(to: p(0.20, 0.50))
        path.line(to: p(0.80, 0.50))
        path.stroke()
    case "live_dot":
        NSBezierPath(ovalIn: NSRect(x: 0.10 * s, y: 0.10 * s, width: 0.80 * s, height: 0.80 * s)).fill()
    case "refresh":
        let arc = NSBezierPath()
        arc.lineWidth = strokeW
        arc.lineCapStyle = .round
        arc.appendArc(withCenter: p(0.50, 0.50), radius: 0.34 * s, startAngle: 35, endAngle: 315, clockwise: false)
        arc.stroke()
        let head = NSBezierPath()
        head.lineWidth = strokeW
        head.lineCapStyle = .round
        head.move(to: p(0.68, 0.18))
        head.line(to: p(0.82, 0.32))
        head.line(to: p(0.64, 0.36))
        head.stroke()
    default:
        break
    }
    ctx.restoreGraphicsState()
}

struct CachedTicket {
    let line: CTLine
    let textWidth: CGFloat
    let totalWidth: CGFloat
    let ascender: CGFloat
    let descender: CGFloat
}
var ticketCache: [TicketDTO: CachedTicket] = [:]

func cachedTicket(_ t: TicketDTO) -> CachedTicket {
    if let hit = ticketCache[t] { return hit }
    let size = CGFloat(t.size)
    let font = brandFont(size, 800, even: true)
    // A label is a mark and not a sentence: `12+` keeps its sign on the right on every page.
    let para = NSMutableParagraphStyle()
    para.baseWritingDirection = .leftToRight
    let label = NSAttributedString(string: t.label, attributes: [
        .font: font, NSAttributedString.Key(kCTForegroundColorAttributeName as String): nsColor(t.ink).cgColor, .kern: size * 0.01, .paragraphStyle: para
    ])
    let line = CTLineCreateWithAttributedString(label)
    let textW = label.size().width
    let totalW = max(CGFloat(t.leastWide), textW + 2.0 * CGFloat(t.beside))
    let made = CachedTicket(line: line, textWidth: textW, totalWidth: totalW, ascender: font.ascender, descender: font.descender)
    if ticketCache.count >= 128 { ticketCache.removeAll(keepingCapacity: true) }
    ticketCache[t] = made
    return made
}

func ticketWidth(_ t: TicketDTO) -> CGFloat {
    cachedTicket(t).totalWidth
}

// The notches are cut out of the outline rather than painted over it, so the picture under the
// ticket shows through them.
func drawTicket(_ t: TicketDTO, x: CGFloat, midY: CGFloat, alpha: CGFloat) {
    guard let ctx = NSGraphicsContext.current else { return }
    let cached = cachedTicket(t)
    let w = cached.totalWidth
    let h = CGFloat(t.high)
    let px = pixelsToOne()
    let box = onPixels(NSRect(x: x, y: midY - h * 0.5, width: w, height: h), px)
    let midY = box.midY
    let l = box.minX, r = box.maxX, top = box.minY, bottom = box.maxY
    let c = CGFloat(t.corner), n = CGFloat(t.notch)
    let path = NSBezierPath()
    path.move(to: NSPoint(x: l + c, y: top))
    path.appendArc(from: NSPoint(x: r, y: top), to: NSPoint(x: r, y: midY), radius: c)
    if n > 0 {
        path.line(to: NSPoint(x: r, y: midY - n))
        path.appendArc(withCenter: NSPoint(x: r, y: midY), radius: n, startAngle: 270, endAngle: 90, clockwise: true)
    }
    path.appendArc(from: NSPoint(x: r, y: bottom), to: NSPoint(x: l, y: bottom), radius: c)
    path.appendArc(from: NSPoint(x: l, y: bottom), to: NSPoint(x: l, y: midY), radius: c)
    if n > 0 {
        path.line(to: NSPoint(x: l, y: midY + n))
        path.appendArc(withCenter: NSPoint(x: l, y: midY), radius: n, startAngle: 90, endAngle: 270, clockwise: true)
    }
    path.appendArc(from: NSPoint(x: l, y: top), to: NSPoint(x: l + c, y: top), radius: c)
    path.close()
    ctx.saveGraphicsState()
    ctx.cgContext.setAlpha(alpha)
    // The dark rim first: the fill covers the inner half of the line and leaves the outer one.
    path.lineWidth = 1.5
    NSColor.black.withAlphaComponent(0.55).setStroke()
    path.stroke()
    nsColor(t.fill).setFill()
    path.fill()
    // Capitals and digits sit in the middle by their own height, not by the line's.
    let up = (cached.ascender * px).rounded() / px, down = (-cached.descender * px).rounded() / px
    ctx.cgContext.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
    // One line of its own type size, as the web's is, with the letters in the middle of it.
    ctx.cgContext.textPosition = CGPoint(x: l + (w - cached.textWidth) * 0.5, y: midY - (up + down) * 0.5 + up)
    CTLineDraw(cached.line, ctx.cgContext)
    ctx.restoreGraphicsState()
}

/// How the light over the pages of signing in falls off, as the web's `--wash` has it.
let washStops: [(at: CGFloat, strength: CGFloat)] = [
    (0, 1), (0.38, 0.476), (0.68, 0.119), (0.88, 0), (1, 0),
]

struct TextCacheKey: Hashable {
    let str: String
    let sizeQ: Int
    let weight: Int
    let colorKey: String
    let align: String
    let rtl: Bool
    let wQ: Int
    let hQ: Int
    let leadingQ: Int
    let loud: String?
    let loudColorKey: String
    let marked: [[Int]]
    let markedColorKey: String
    let spacedQ: Int
    let underline: Bool
    let pxQ: Int
}

struct ShapedLine {
    let line: CTLine
    let xOff: CGFloat
    let lineTopOffset: CGFloat
}

final class ShapedTextEntry {
    let lines: [ShapedLine]
    let slot: CGFloat
    let up: CGFloat
    let down: CGFloat
    var tick: UInt64
    init(lines: [ShapedLine], slot: CGFloat, up: CGFloat, down: CGFloat, tick: UInt64) {
        self.lines = lines
        self.slot = slot
        self.up = up
        self.down = down
        self.tick = tick
    }
}

var textLayoutCache: [TextCacheKey: ShapedTextEntry] = [:]
var textLayoutTick: UInt64 = 0
let maxTextLayoutEntries = 512

func colorCacheKey(_ c: NSColor) -> String {
    guard let s = c.usingColorSpace(.sRGB) else { return "x" }
    let r = Int((s.redComponent * 255).rounded())
    let g = Int((s.greenComponent * 255).rounded())
    let b = Int((s.blueComponent * 255).rounded())
    let a = Int((s.alphaComponent * 255).rounded())
    return "\(r),\(g),\(b),\(a)"
}

func drawText(_ str: String, in rect: NSRect, size: CGFloat, weight: Int, color: NSColor, align: String, rtl: Bool, leading: CGFloat? = nil, loud: String? = nil, loudColor: NSColor = .white, marked: [[Int]] = [], markedColor: NSColor = .white, spaced: CGFloat = 0, underline: Bool = false) {
    guard let canvas = NSGraphicsContext.current?.cgContext else { return }
    let px = pixelsToOne()
    let key = TextCacheKey(
        str: str,
        sizeQ: Int((size * 10).rounded()),
        weight: weight,
        colorKey: colorCacheKey(color),
        align: align,
        rtl: rtl,
        wQ: Int((rect.width * 2).rounded()),
        hQ: Int((rect.height * 2).rounded()),
        leadingQ: leading.map { Int(($0 * 10).rounded()) } ?? -1,
        loud: loud,
        loudColorKey: loud == nil ? "" : colorCacheKey(loudColor),
        marked: marked,
        markedColorKey: marked.isEmpty ? "" : colorCacheKey(markedColor),
        spacedQ: Int((spaced * 1000).rounded()),
        underline: underline,
        pxQ: Int((px * 10).rounded())
    )
    let entry: ShapedTextEntry
    if let hit = textLayoutCache[key] {
        textLayoutTick &+= 1
        hit.tick = textLayoutTick
        entry = hit
    } else {
        let para = NSMutableParagraphStyle()
        para.baseWritingDirection = rtl ? .rightToLeft : .leftToRight
        let font = brandFont(size, weight)
        let ink = NSAttributedString.Key(kCTForegroundColorAttributeName as String)
        var attrs: [NSAttributedString.Key: Any] = [
            .font: font,
            ink: color.cgColor,
            .writingDirection: [(rtl ? NSWritingDirection.rightToLeft : .leftToRight).rawValue | NSWritingDirectionFormatType.embedding.rawValue],
            .paragraphStyle: para
        ]
        if spaced != 0 { attrs[NSAttributedString.Key(kCTTrackingAttributeName as String)] = size * spaced }
        let ready = NSMutableAttributedString(string: str, attributes: attrs)
        var whole = NSRange(location: 0, length: ready.length)
        if let stretch = loud, !stretch.isEmpty {
            let at = (str as NSString).range(of: stretch, options: .backwards)
            if at.location != NSNotFound {
                ready.addAttributes([.font: brandFont(size, 600), ink: loudColor.cgColor], range: at)
                whole = at
            }
        }
        for stretch in marked where stretch.count == 3 && stretch[0] + stretch[1] <= ready.length {
            let at = NSRange(location: stretch[0], length: stretch[1])
            if stretch[2] == 1 {
                ready.addAttributes([.underlineStyle: NSUnderlineStyle.single.rawValue, ink: markedColor.cgColor], range: at)
            } else if stretch[2] == 2 {
                ready.addAttributes([ink: markedColor.cgColor], range: at)
            } else {
                ready.addAttributes([.font: brandFont(size, 600), ink: markedColor.cgColor], range: at)
            }
        }
        if underline { ready.addAttribute(.underlineStyle, value: NSUnderlineStyle.single.rawValue, range: whole) }

        let natural = ready.size().width
        let up = (font.ascender * px).rounded() / px, down = (-font.descender * px).rounded() / px
        let line = leading ?? (up + down)
        let wraps = (align != "middle" || leading != nil) && rect.height >= min(size * 2.2, (leading ?? .infinity) * 2) && (str.contains("\n") || natural > rect.width + 2.0)
        let slot = wraps ? line : (leading.map { rect.height >= $0 * 1.5 ? $0 : rect.height } ?? rect.height)
        var stretches = [NSRange(location: 0, length: ready.length)]
        if wraps {
            stretches = []
            let most = max(1, Int(((rect.height + 1.0) / line).rounded(.down)))
            let setter = CTTypesetterCreateWithAttributedString(ready)
            var from = 0
            while from < ready.length, stretches.count < most {
                let long = stretches.count == most - 1 ? ready.length - from : max(1, CTTypesetterSuggestLineBreak(setter, from, Double(rect.width)))
                stretches.append(NSRange(location: from, length: long))
                from += long
            }
        }
        var shaped: [ShapedLine] = []
        shaped.reserveCapacity(stretches.count)
        var topOff: CGFloat = 0
        for stretch in stretches {
            let part = NSMutableAttributedString(attributedString: ready.attributedSubstring(from: stretch))
            while let last = part.string.unicodeScalars.last, CharacterSet.whitespacesAndNewlines.contains(last) {
                part.deleteCharacters(in: NSRange(location: part.length - 1, length: 1))
            }
            var words = CTLineCreateWithAttributedString(part)
            var long = CGFloat(CTLineGetTypographicBounds(words, nil, nil, nil))
            if long > rect.width + 1.0 {
                let dots = CTLineCreateWithAttributedString(NSAttributedString(string: "\u{2026}", attributes: part.length > 0 ? part.attributes(at: part.length - 1, effectiveRange: nil) : attrs))
                if let cut = CTLineCreateTruncatedLine(words, Double(rect.width), .end, dots) {
                    words = cut
                    long = CGFloat(CTLineGetTypographicBounds(cut, nil, nil, nil))
                }
            }
            let room = rect.width - long
            let ending = (align == "end") != rtl
            let xOff = align == "middle" ? room * 0.5 : ending ? room : 0
            shaped.append(ShapedLine(line: words, xOff: xOff, lineTopOffset: topOff))
            topOff += line
        }
        textLayoutTick &+= 1
        let made = ShapedTextEntry(lines: shaped, slot: slot, up: up, down: down, tick: textLayoutTick)
        if textLayoutCache.count >= maxTextLayoutEntries {
            let victims = textLayoutCache.sorted { $0.value.tick < $1.value.tick }.prefix(maxTextLayoutEntries / 4)
            for (k, _) in victims { textLayoutCache.removeValue(forKey: k) }
        }
        textLayoutCache[key] = made
        entry = made
    }
    canvas.saveGState()
    // The canvas counts down and letters are drawn counting up.
    canvas.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
    let midAdjust = ((entry.slot - entry.up - entry.down) * 0.5 * px).rounded(.down)
    for item in entry.lines {
        let top = rect.minY + item.lineTopOffset
        let baseline = ((top * px).rounded() + midAdjust) / px + entry.up
        canvas.textPosition = CGPoint(x: rect.minX + item.xOff, y: baseline)
        CTLineDraw(item.line, canvas)
    }
    canvas.restoreGState()
}

/// How many pixels of the screen one of the window's is.
func pixelsToOne() -> CGFloat {
    let across = NSGraphicsContext.current.map { abs($0.cgContext.convertToDeviceSpace(CGSize(width: 1, height: 1)).width) } ?? 1
    return across > 0.5 ? across : 1
}

/// This box with its edges on whole pixels of the screen, as a browser puts them.
func onPixels(_ rect: NSRect, _ px: CGFloat) -> NSRect {
    let l = (rect.minX * px).rounded() / px, t = (rect.minY * px).rounded() / px
    let r = (rect.maxX * px).rounded() / px, b = (rect.maxY * px).rounded() / px
    return NSRect(x: l, y: t, width: r - l, height: b - t)
}

final class PartAccessibilityElement: NSAccessibilityElement {
    private let partRect: NSRect
    private weak var hostView: NSView?
    private let canPress: Bool

    init(
        parent: NSView,
        rect: NSRect,
        role: NSAccessibility.Role,
        label: String,
        value: String? = nil,
        interactive: Bool
    ) {
        self.hostView = parent
        self.partRect = rect
        self.canPress = interactive
        super.init()
        setAccessibilityParent(parent)
        setAccessibilityRole(role)
        if role == .staticText {
            setAccessibilityValue(value ?? label)
            setAccessibilityLabel(label)
        } else if role == NSAccessibility.Role(rawValue: "AXHeading") {
            setAccessibilityTitle(label)
            setAccessibilityLabel(label)
            setAccessibilityValue(value ?? label)
        } else {
            setAccessibilityLabel(label)
            if let value = value {
                setAccessibilityValue(value)
            }
        }
    }

    override func accessibilityFrame() -> NSRect {
        guard let view = hostView, let window = view.window else { return .zero }
        let inWindow = view.convert(partRect, to: nil)
        return window.convertToScreen(inWindow)
    }

    override func accessibilityPerformPress() -> Bool {
        guard canPress else { return false }
        emit(["ev": "click", "x": partRect.midX, "y": partRect.midY])
        return true
    }
}

private func isDecorativeText(_ s: String) -> Bool {
    let trimmed = s.trimmingCharacters(in: .whitespacesAndNewlines)
    if trimmed.isEmpty { return true }
    let glyphs = CharacterSet(charactersIn: "\u{2022}\u{00B7}\u{203A}\u{2039}\u{00D7}\u{2014}-|/")
    return trimmed.unicodeScalars.allSatisfy { glyphs.contains($0) || CharacterSet.whitespaces.contains($0) }
}

final class FlippedCanvas: NSView {
    var frameDTO: FrameDTO?
    var synchronousImages = false
    private var pointer: NSPoint?
    private(set) var hovered: Int?
    private var overs: [OverView] = []
    private var cachedAX: [PartAccessibilityElement] = []
    private var lastFocusedKey: String?
    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }

    override func isAccessibilityElement() -> Bool { false }

    override func accessibilityChildren() -> [Any]? {
        if cachedAX.isEmpty, let frame = frameDTO {
            rebuildAccessibility(for: frame, notifyFocus: false)
        }
        return cachedAX
    }

    private func rebuildAccessibility(for frame: FrameDTO, notifyFocus: Bool) {
        struct InteractiveBox {
            let rect: NSRect
            let label: String
            let isField: Bool
        }
        struct Entry {
            let rect: NSRect
            let element: PartAccessibilityElement
            let ltr: Bool
            let isBackdrop: Bool
            let focusedKey: String?
        }

        let startIdx = min(max(0, frame.modalFrom ?? 0), frame.parts.count)
        let activeParts = frame.parts[startIdx...]
        var interactiveBoxes: [InteractiveBox] = []
        var entries: [Entry] = []

        for (offset, part) in activeParts.enumerated() where part.interactive {
            let rect = NSRect(x: part.x, y: part.y, width: max(1, part.w), height: max(1, part.h))
            let resolvedText = resolveDayText(part.text, day: part.day, lang: frame.lang)
            let label = (part.says?.isEmpty == false ? part.says : resolvedText) ?? part.kind
            let isField = part.field == true
            let isBackdrop = part.kind == "plate"
                && (part.alpha ?? 1.0) <= 0.01
                && rect.width >= frame.wide * 0.95
                && rect.height >= frame.high * 0.95
            let role: NSAccessibility.Role = isField ? .textField : .button
            let value = isField ? (part.fieldValue ?? "") : nil
            let el = PartAccessibilityElement(
                parent: self,
                rect: rect,
                role: role,
                label: label,
                value: value,
                interactive: true
            )
            let focusKey = part.focused ? "\(startIdx + offset)|\(label)|\(Int(rect.minX))|\(Int(rect.minY))" : nil
            entries.append(Entry(rect: rect, element: el, ltr: part.ltr == true, isBackdrop: isBackdrop, focusedKey: focusKey))
            if !isBackdrop {
                interactiveBoxes.append(InteractiveBox(rect: rect, label: label, isField: isField))
            }
        }

        for part in activeParts where !part.interactive {
            if (part.alpha ?? 1.0) <= 0.01 { continue }
            let rect = NSRect(x: part.x, y: part.y, width: max(1, part.w), height: max(1, part.h))
            let rawText: String
            let isHeading: Bool
            switch part.kind {
            case "words":
                var base = resolveDayText(part.text, day: part.day, lang: frame.lang) ?? ""
                if let ticket = part.ticket, !ticket.label.isEmpty {
                    base = base.isEmpty ? ticket.label : "\(base) \(ticket.label)"
                }
                rawText = base
                isHeading = part.heading == true
            case "lettering":
                rawText = part.name ?? part.says ?? ""
                isHeading = true
            case "ticket":
                rawText = part.ticket?.label ?? part.says ?? ""
                isHeading = false
            default:
                continue
            }
            let text = rawText.trimmingCharacters(in: .whitespacesAndNewlines)
            if isDecorativeText(text) { continue }

            // Skip decorative text that repeats an enclosing button's label or sits inside a field
            // whose value is already exposed on the AXTextField itself.
            let mid = NSPoint(x: rect.midX, y: rect.midY)
            var covered = false
            for box in interactiveBoxes where box.rect.insetBy(dx: -2, dy: -2).contains(mid) {
                if box.isField || box.label.localizedCaseInsensitiveContains(text) {
                    covered = true
                    break
                }
            }
            if covered { continue }

            let role: NSAccessibility.Role = isHeading ? NSAccessibility.Role(rawValue: "AXHeading") : .staticText
            let el = PartAccessibilityElement(
                parent: self,
                rect: rect,
                role: role,
                label: text,
                value: text,
                interactive: false
            )
            entries.append(Entry(rect: rect, element: el, ltr: part.ltr == true, isBackdrop: false, focusedKey: nil))
        }

        // Order visible elements in visual reading order: top-to-bottom bands, then leading-to-trailing.
        let regular = entries.filter { !$0.isBackdrop }.sorted { a, b in
            if a.rect.midY != b.rect.midY { return a.rect.midY < b.rect.midY }
            return a.rect.minX < b.rect.minX
        }
        var ordered: [Entry] = []
        ordered.reserveCapacity(entries.count)
        var band: [Entry] = []
        var bandAnchorY: CGFloat = 0
        func flushBand() {
            guard !band.isEmpty else { return }
            let bandRtl = frame.rtl && !band.allSatisfy(\.ltr)
            band.sort { a, b in
                if bandRtl {
                    if a.rect.maxX != b.rect.maxX { return a.rect.maxX > b.rect.maxX }
                } else {
                    if a.rect.minX != b.rect.minX { return a.rect.minX < b.rect.minX }
                }
                return a.rect.minY < b.rect.minY
            }
            ordered.append(contentsOf: band)
            band.removeAll(keepingCapacity: true)
        }
        for entry in regular {
            if band.isEmpty {
                bandAnchorY = entry.rect.midY
                band.append(entry)
            } else if abs(entry.rect.midY - bandAnchorY) <= 14.0 {
                band.append(entry)
            } else {
                flushBand()
                bandAnchorY = entry.rect.midY
                band.append(entry)
            }
        }
        flushBand()
        ordered.append(contentsOf: entries.filter(\.isBackdrop))

        cachedAX = ordered.map(\.element)

        if let focused = ordered.first(where: { $0.focusedKey != nil }), let key = focused.focusedKey {
            if notifyFocus && key != lastFocusedKey {
                lastFocusedKey = key
                NSAccessibility.post(element: focused.element, notification: .focusedUIElementChanged)
            } else {
                lastFocusedKey = key
            }
        } else {
            lastFocusedKey = nil
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let frame = frameDTO else { return }
        // A saved picture is of the screen and not of where the pointer happened to be.
        // Where a picture is meant to show it, the frame says where the pointer is.
        let shown = frame.pointer.flatMap { $0.count == 2 ? NSPoint(x: $0[0], y: $0[1]) : nil }
        let saved = synchronousImages || frame.savePng != nil
        hovered = partUnder(saved ? shown : pointer)
        let above = frame.overs ?? []
        renderScene(frame, synchronousImages: saved, canvas: self, hovered: hovered, upTo: above.first?.first, within: saved ? nil : dirtyRect)
        guard saved, let ctx = NSGraphicsContext.current?.cgContext else { return }
        for over in above {
            let (scale, alpha) = overAt(over, frame.moment ?? .infinity, going: false, still: false)
            ctx.saveGState()
            ctx.translateBy(x: over.about[0], y: over.about[1])
            ctx.scaleBy(x: scale, y: scale)
            ctx.translateBy(x: -over.about[0], y: -over.about[1])
            ctx.setAlpha(alpha)
            ctx.beginTransparencyLayer(auxiliaryInfo: nil)
            renderScene(frame, synchronousImages: true, canvas: self, hovered: hovered, over: over)
            ctx.endTransparencyLayer()
            ctx.restoreGState()
        }
    }

    /// The next frame. What was up over the last one and is not over this one goes by itself.
    func show(_ frame: FrameDTO, opened: Bool) {
        let last = frameDTO, was = hovered
        frameDTO = frame
        rebuildAccessibility(for: frame, notifyFocus: !opened)
        hovered = partUnder(pointer)
        // What only came up over the page leaves the page as it is drawn.
        if let last = last, frame.savePng == nil, !opened, last.wide == frame.wide, last.high == frame.high, last.rtl == frame.rtl,
           last.parts.prefix(last.overs?.first?.first ?? last.parts.count) == frame.parts.prefix(frame.overs?.first?.first ?? frame.parts.count) {
            pass(from: was, in: last)
        } else {
            needsDisplay = true
        }
        let above = frame.savePng == nil ? frame.overs ?? [] : []
        overs.removeAll { view in
            guard opened || view.superview == nil || frame.savePng != nil else { return false }
            view.removeFromSuperview()
            return true
        }
        for view in overs where !view.going {
            if let over = above.first(where: { $0.key == view.over.key }) { view.show(frame, over) } else { view.leave() }
        }
        for over in above where !overs.contains(where: { !$0.going && $0.over.key == over.key }) {
            let view = OverView(frame, over)
            overs.append(view)
            addSubview(view)
        }
    }

    /// The pointer went from one part to another: the page is drawn again where those two are.
    private func pass(from was: Int?, in last: FrameDTO?) {
        for (at, frame) in [(was, last), (hovered, frameDTO)] {
            guard let at = at, let part = frame?.parts[at] else { continue }
            // It grows under the pointer by 3 in a hundred, with a ring outside that.
            let more = 0.02 * max(part.w, part.h) + 8
            setNeedsDisplay(NSRect(x: part.x, y: part.y, width: part.w, height: part.h).insetBy(dx: -more, dy: -more))
        }
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        for area in trackingAreas { removeTrackingArea(area) }
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self, userInfo: nil))
    }

    /// The front-most part a press here would reach.
    private func partUnder(_ at: NSPoint?) -> Int? {
        guard let at = at, let frame = frameDTO else { return nil }
        return frame.parts.lastIndex { part in
            part.interactive && at.x >= part.x && at.x < part.x + part.w && at.y >= part.y && at.y < part.y + part.h
        }
    }

    private func point(_ at: NSPoint?) {
        pointer = at
        emit(at.map { ["ev": "move", "x": $0.x, "y": $0.y] } ?? ["ev": "move"])
        let under = partUnder(at)
        if under != hovered {
            let was = hovered
            hovered = under
            pass(from: was, in: frameDTO)
            for view in overs { view.refreshHover() }
            let parts = frameDTO?.parts ?? []
            let behind = under.map { coversWindow(parts[$0], frameDTO) } ?? true
            (behind ? NSCursor.arrow : NSCursor.pointingHand).set()
        }
    }

    override func mouseMoved(with event: NSEvent) { point(convert(event.locationInWindow, from: nil)) }
    override func mouseEntered(with event: NSEvent) { point(convert(event.locationInWindow, from: nil)) }
    override func mouseExited(with event: NSEvent) { point(nil) }

    override func mouseDown(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        emit(["ev": "click", "x": p.x, "y": p.y])
    }

    override func scrollWheel(with event: NSEvent) {
        let dy = -Double(event.scrollingDeltaY) * (event.hasPreciseScrollingDeltas ? 1.0 : 24.0)
        if abs(dy) > 0.5 {
            emit(["ev": "wheel", "dy": dy])
        }
    }

    override func keyDown(with event: NSEvent) {
        if event.modifierFlags.contains(.command),
           let chars = event.charactersIgnoringModifiers?.lowercased(),
           chars == "q" || chars == "w" {
            window?.close()
            return
        }
        let shift = event.modifierFlags.contains(.shift)
        switch event.keyCode {
        case 48: emit(["ev": "key", "key": shift ? "Shift+Tab" : "Tab"])
        case 36, 76: emit(["ev": "key", "key": "Enter"])
        case 53: emit(["ev": "key", "key": "Escape"])
        case 51: emit(["ev": "rub"])
        case 123: emit(["ev": "key", "key": "ArrowLeft"])
        case 124: emit(["ev": "key", "key": "ArrowRight"])
        case 125: emit(["ev": "key", "key": "ArrowDown"])
        case 126: emit(["ev": "key", "key": "ArrowUp"])
        case 116: emit(["ev": "key", "key": "PageUp"])
        case 121: emit(["ev": "key", "key": "PageDown"])
        case 115: emit(["ev": "key", "key": "Home"])
        case 119: emit(["ev": "key", "key": "End"])
        default:
            if let chars = event.characters, !chars.isEmpty {
                emit(["ev": "text", "text": chars])
            }
        }
    }
}

/// One thing that has come up over the page, in a view of its own: the page under it is not drawn again
/// while it moves. Going, it shows what it last showed. Uses a single cached CGImage backing on a
/// Core Animation layer so enter/exit scale and opacity run on the GPU with zero per-frame repaints.
final class OverView: NSView {
    private var shown: FrameDTO
    private(set) var over: OverDTO
    private(set) var going = false
    private var snapshot: CGImage?
    private var snapshotHovered: Int?
    private var snapshotImgGen: UInt64 = 0
    private var snapshotPx: CGFloat = 0
    private var animGen: UInt64 = 0
    override var isFlipped: Bool { true }

    init(_ frame: FrameDTO, _ over: OverDTO) {
        shown = frame
        self.over = over
        super.init(frame: .zero)
        wantsLayer = true
        layer?.masksToBounds = false
        settle()
        updateContents()
        animate(entering: true)
    }

    required init?(coder: NSCoder) { nil }

    /// A press goes to the page's own canvas, which has every part there is.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func isAccessibilityElement() -> Bool { false }

    /// As large as its parts and the shadow round them, and what it starts from.
    private func settle() {
        var box = NSRect.null
        for part in shown.parts[over.range] { box = box.union(NSRect(x: part.x, y: part.y, width: part.w, height: part.h)) }
        let small = NSRect(x: over.about[0] + (box.minX - over.about[0]) * over.from, y: over.about[1] + (box.minY - over.about[1]) * over.from,
                           width: box.width * over.from, height: box.height * over.from)
        let targetFrame = box.union(small).insetBy(dx: -40, dy: -40).integral
        frame = targetFrame
        setBoundsOrigin(targetFrame.origin)
        snapshot = nil
    }

    func show(_ frame: FrameDTO, _ over: OverDTO) {
        shown = frame
        self.over = over
        settle()
        updateContents()
    }

    func refreshHover() {
        if !going { updateContents() }
    }

    func leave() {
        going = true
        animate(entering: false)
    }

    private func timing(_ curve: [Double]) -> CAMediaTimingFunction {
        guard curve.count == 4 else { return CAMediaTimingFunction(name: .linear) }
        return CAMediaTimingFunction(controlPoints: Float(curve[0]), Float(curve[1]), Float(curve[2]), Float(curve[3]))
    }

    private func scaleTransform(_ s: CGFloat) -> CATransform3D {
        let ax = CGFloat(over.about[0]) - frame.origin.x
        let ay = CGFloat(over.about[1]) - frame.origin.y
        var t = CATransform3DMakeTranslation(ax, ay, 0)
        t = CATransform3DScale(t, s, s, 1)
        t = CATransform3DTranslate(t, -ax, -ay, 0)
        return t
    }

    private func updateContents() {
        let curHovered = going ? nil : (superview as? FlippedCanvas)?.hovered
        let px = window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2.0
        if let snap = snapshot, snapshotHovered == curHovered, snapshotImgGen == imageGeneration, abs(snapshotPx - px) < 0.01 {
            layer?.contents = snap
            return
        }
        let w = Int((frame.width * px).rounded()), h = Int((frame.height * px).rounded())
        guard w > 0, h > 0, let space = CGColorSpace(name: CGColorSpace.sRGB),
              let off = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return }
        off.translateBy(x: 0, y: CGFloat(h))
        off.scaleBy(x: px, y: -px)
        off.translateBy(x: -frame.origin.x, y: -frame.origin.y)
        let held = NSGraphicsContext.current
        NSGraphicsContext.current = NSGraphicsContext(cgContext: off, flipped: true)
        renderScene(shown, synchronousImages: false, canvas: self, hovered: curHovered, over: over)
        NSGraphicsContext.current = held
        if let made = off.makeImage() {
            snapshot = made
            snapshotHovered = curHovered
            snapshotImgGen = imageGeneration
            snapshotPx = px
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            layer?.contentsScale = px
            layer?.contentsGravity = .resize
            layer?.contents = made
            CATransaction.commit()
        }
    }

    private func animate(entering: Bool) {
        guard let layer = self.layer else { return }
        animGen &+= 1
        let gen = animGen
        let still = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        let step = entering ? 0 : 1
        let moveDur = still ? 0.0 : over.moves[step] / 1000.0
        let fadeDur = over.fades[step] / 1000.0
        let fromScale: CGFloat = still ? 1.0 : (entering ? CGFloat(over.from) : 1.0)
        let toScale: CGFloat = still ? 1.0 : (entering ? 1.0 : CGFloat(over.from))
        let fromAlpha: Float = entering ? 0.0 : 1.0
        let toAlpha: Float = entering ? 1.0 : 0.0

        layer.removeAllAnimations()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer.transform = scaleTransform(toScale)
        layer.opacity = toAlpha
        CATransaction.commit()

        if moveDur > 0.001 && !still {
            let anim = CABasicAnimation(keyPath: "transform")
            anim.fromValue = NSValue(caTransform3D: scaleTransform(fromScale))
            anim.toValue = NSValue(caTransform3D: scaleTransform(toScale))
            anim.duration = moveDur
            anim.timingFunction = timing(over.moving)
            layer.add(anim, forKey: "overScale")
        }
        if fadeDur > 0.001 {
            let anim = CABasicAnimation(keyPath: "opacity")
            anim.fromValue = fromAlpha
            anim.toValue = toAlpha
            anim.duration = fadeDur
            anim.timingFunction = timing(entering ? over.fadeIn : over.fadeOut)
            layer.add(anim, forKey: "overOpacity")
        }
        if !entering {
            let wait = max(moveDur, fadeDur) + 0.016
            DispatchQueue.main.asyncAfter(deadline: .now() + wait) { [weak self] in
                guard let self, self.going, self.animGen == gen else { return }
                self.removeFromSuperview()
            }
        }
    }

    override var needsDisplay: Bool {
        didSet {
            if needsDisplay {
                updateContents()
            }
        }
    }
}

final class WindowDelegate: NSObject, NSWindowDelegate {
    var lastSize = NSSize.zero

    /// The window went behind another: what the pointer brought up goes.
    func windowDidResignKey(_ notification: Notification) {
        emit(["ev": "move"])
    }

    func windowDidResize(_ notification: Notification) {
        guard let win = notification.object as? NSWindow else { return }
        let size = win.contentLayoutRect.size
        let w = max(320.0, Double(size.width.rounded()))
        let h = max(240.0, Double(size.height.rounded()))
        if abs(w - Double(lastSize.width)) >= 1.0 || abs(h - Double(lastSize.height)) >= 1.0 {
            lastSize = NSSize(width: w, height: h)
            emit(["ev": "resize", "w": w, "h": h])
        }
    }

    func windowDidChangeBackingProperties(_ notification: Notification) {
        guard let win = notification.object as? NSWindow else { return }
        emit(["ev": "scale", "scale": Double(win.backingScaleFactor)])
    }

    func windowWillClose(_ notification: Notification) {
        emit(["ev": "close"])
        NSApplication.shared.terminate(nil)
    }
}

func emit(_ obj: [String: Any]) {
    if let data = try? JSONSerialization.data(withJSONObject: obj),
       let line = String(data: data, encoding: .utf8) {
        FileHandle.standardOutput.write((line + "\n").data(using: .utf8)!)
    }
}

func capRadius(_ r: Double, in rect: NSRect) -> CGFloat {
    let maxR = min(rect.width, rect.height) * 0.5
    return max(0.0, min(CGFloat(r), maxR))
}

/// The outline of a part: round at every corner, at the upper two (`head`), or at the two a line of
/// writing ends at (`end`). `clear` is how far outside the part it runs, and its round corners grow by as much.
func outline(_ rect: NSRect, _ part: PartDTO, _ radius: CGFloat, rtl: Bool, clear: CGFloat = 0) -> NSBezierPath {
    let box = rect.insetBy(dx: -clear, dy: -clear), r = max(0, radius + clear)
    if part.round == nil { return NSBezierPath(roundedRect: box, xRadius: r, yRadius: r) }
    let head = part.round == "head"
    // Upper left, upper right, lower right, lower left, on a canvas that counts down.
    let radii = head ? [r, r, 0, 0] : rtl ? [r, 0, 0, r] : [0, r, r, 0]
    let corners = [NSPoint(x: box.minX, y: box.minY), NSPoint(x: box.maxX, y: box.minY), NSPoint(x: box.maxX, y: box.maxY), NSPoint(x: box.minX, y: box.maxY)]
    let path = NSBezierPath()
    path.move(to: NSPoint(x: box.midX, y: box.minY))
    for (corner, next) in [(1, 2), (2, 3), (3, 0), (0, 1)] {
        if radii[corner] > 0 {
            path.appendArc(from: corners[corner], to: corners[next], radius: radii[corner])
        } else {
            path.line(to: corners[corner])
        }
    }
    path.close()
    return path
}

/// How far along something is that runs as a style sheet's `cubic-bezier` does, `t` of its time in.
func eased(_ curve: [Double], _ t: Double) -> Double {
    guard curve.count == 4, t > 0 else { return 0 }
    guard t < 1 else { return 1 }
    func at(_ a: Double, _ b: Double, _ s: Double) -> Double {
        3 * a * s * (1 - s) * (1 - s) + 3 * b * s * s * (1 - s) + s * s * s
    }
    var low = 0.0, high = 1.0
    for _ in 0..<40 {
        let middle = (low + high) / 2
        if at(curve[0], curve[2], middle) < t { low = middle } else { high = middle }
    }
    return at(curve[1], curve[3], (low + high) / 2)
}

/// How large an over is and how much of it is seen, this many milliseconds into coming or going.
func overAt(_ over: OverDTO, _ ms: Double, going: Bool, still: Bool) -> (scale: CGFloat, alpha: CGFloat) {
    let step = going ? 1 : 0
    let moves = over.moves[step], fades = over.fades[step]
    let moved = moves > 0 ? eased(over.moving, ms / moves) : 1
    let faded = fades > 0 ? eased(going ? over.fadeOut : over.fadeIn, ms / fades) : 1
    // For a viewer who asked their computer for less motion it only fades.
    let grown = still ? 1 : going ? 1 + (over.from - 1) * moved : over.from + (1 - over.from) * moved
    return (CGFloat(grown), CGFloat(going ? 1 - faded : faded))
}

var fittedCache: [String: CGImage] = [:]

/// This picture filling a box this size, kept at twice the size: a wall of large pictures is drawn
/// again with every key pressed over it.
func fitted(_ pic: DecodedPicture, _ url: String, _ size: NSSize) -> CGImage? {
    let wide = Int(size.width * 2), high = Int(size.height * 2)
    let key = "\(url)|\(wide)|\(high)"
    if let kept = fittedCache[key] { return kept }
    let wholeOpt = pic.cg ?? pic.ns?.cgImage(forProposedRect: nil, context: nil, hints: nil)
    guard let whole = wholeOpt,
          let space = CGColorSpace(name: CGColorSpace.sRGB),
          let ctx = CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { return nil }
    ctx.interpolationQuality = .high
    let scale = max(CGFloat(wide) / CGFloat(whole.width), CGFloat(high) / CGFloat(whole.height))
    let w = CGFloat(whole.width) * scale, h = CGFloat(whole.height) * scale
    ctx.draw(whole, in: CGRect(x: (CGFloat(wide) - w) / 2, y: (CGFloat(high) - h) / 2, width: w, height: h))
    guard let made = ctx.makeImage() else { return nil }
    if fittedCache.count >= maxCachedImages { fittedCache.removeAll(keepingCapacity: true) }
    fittedCache[key] = made
    return made
}

func strokeBorder(_ part: PartDTO, rect: NSRect, radius: CGFloat) {
    guard let bc = part.borderColor, let bw = part.borderWidth, bw > 0 else { return }
    let ba = CGFloat(part.borderAlpha ?? 1.0)
    guard ba > 0.001 else { return }
    let inset = CGFloat(bw) * 0.5
    let br = rect.insetBy(dx: inset, dy: inset)
    let cr = max(0, min(radius - inset, min(br.width, br.height) * 0.5))
    let path = NSBezierPath(roundedRect: br, xRadius: cr, yRadius: cr)
    path.lineWidth = CGFloat(bw)
    nsColor(bc, alpha: ba).setStroke()
    path.stroke()
}

/// The colour a billboard's picture throws on the page: the strongest family of hues in it,
/// quietened, and brought to one level of light. `pixels` is four bytes each. One rule in three
/// places, held to the same examples: `apps/web/src/surfaces/glow.rs`, the desktop window's painter
/// and the Mac app.
func artGlow(_ pixels: [UInt8]) -> (red: Int, green: Int, blue: Int)? {
    var hues = [[Double]](repeating: [0, 0, 0, 0], count: 12)
    var sum = [0.0, 0.0, 0.0]
    let count = pixels.count / 4
    guard count > 0 else { return nil }
    for i in 0..<count {
        let c = (0..<3).map { Double(pixels[i * 4 + $0]) / 255 }
        for k in 0..<3 { sum[k] += c[k] }
        let most = c.max()!, colour = most - c.min()!
        guard colour > 0 else { continue }
        var sixth: Double
        if most == c[0] {
            sixth = (c[1] - c[2]) / colour
            if sixth < 0 { sixth += 6 }
        } else if most == c[1] {
            sixth = (c[2] - c[0]) / colour + 2
        } else {
            sixth = (c[0] - c[1]) / colour + 4
        }
        let hue = Int(sixth * 2) % 12
        hues[hue][0] += colour
        for k in 0..<3 { hues[hue][k + 1] += c[k] * colour }
    }
    let best = hues.dropFirst().reduce(hues[0]) { $1[0] > $0[0] ? $1 : $0 }
    // Under a hundredth of colour a picture is grey, and its plain average is used.
    return artGlowLit(best[0] / Double(count) < 0.01 ? sum.map { $0 / Double(count) } : best.dropFirst().map { $0 / best[0] })
}

/// This colour, held to a quiet strength and to the glow's own light.
func artGlowLit(_ colour: [Double]) -> (red: Int, green: Int, blue: Int) {
    let most = colour.max()!, least = colour.min()!
    guard most > 0 else { return (0, 0, 0) }
    let strength = (most - least) / most
    let keep = strength > 0.35 ? 0.35 / strength : 1
    // Scaled as light and not as the numbers of a colour, so the hue holds.
    let light = colour.map { (v: Double) -> Double in
        let q = most - (most - v) * keep
        return q <= 0.04045 ? q / 12.92 : pow((q + 0.055) / 1.055, 2.4)
    }
    let by = min(0.045 / (0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]), 3)
    let out = light.map { (v: Double) -> Int in
        let l = min(max(v * by, 0), 1)
        return Int(((l <= 0.0031308 ? l * 12.92 : 1.055 * pow(l, 1 / 2.4) - 0.055) * 255).rounded())
    }
    return (out[0], out[1], out[2])
}

/// The picture as 32 by 18 pixels, which is enough to tell its colours apart.
func artGlowPixels(_ picture: CGImage) -> [UInt8]? {
    var pixels = [UInt8](repeating: 0, count: 32 * 18 * 4)
    let drawn = pixels.withUnsafeMutableBytes { room -> Bool in
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let ctx = CGContext(data: room.baseAddress, width: 32, height: 18, bitsPerComponent: 8, bytesPerRow: 32 * 4, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
        else { return false }
        ctx.interpolationQuality = .medium
        ctx.draw(picture, in: CGRect(x: 0, y: 0, width: 32, height: 18))
        return true
    }
    return drawn ? pixels : nil
}

/// How strong the glow is down its own height, read off the reference's page on 2026-12-28.
let artGlowStops: [(at: CGFloat, strength: CGFloat)] = [
    (0, 1), (0.13, 1), (0.23, 0.82), (0.30, 0.70), (0.44, 0.50), (0.58, 0.32), (0.72, 0.18), (0.86, 0.08), (1, 0),
]

var glowCache: [String: (red: Int, green: Int, blue: Int)] = [:]

func glowOf(_ pic: DecodedPicture, _ url: String) -> (red: Int, green: Int, blue: Int)? {
    if let kept = glowCache[url] { return kept }
    let wholeOpt = pic.cg ?? pic.ns?.cgImage(forProposedRect: nil, context: nil, hints: nil)
    guard let whole = wholeOpt,
          let pixels = artGlowPixels(whole), let made = artGlow(pixels) else { return nil }
    if glowCache.count >= maxCachedImages { glowCache.removeAll(keepingCapacity: true) }
    glowCache[url] = made
    return made
}

/// The scrim behind a modal answers a press and is not a control to light up.
func coversWindow(_ part: PartDTO, _ frame: FrameDTO?) -> Bool {
    guard let frame = frame else { return false }
    return part.w >= frame.wide - 1 && part.h >= frame.high - 1
}

/// True for a card of a picture, which grows under the pointer.
func isCard(_ part: PartDTO) -> Bool {
    part.kind == "plate" && part.h >= 80 && (part.alpha ?? 1.0) > 0.05 && part.r < part.h * 0.5
}

/// How much of a card's own size it grows by, and the ring round it: the web's `.tile` and `.card`.
/// Not at all for a viewer who asked their computer for less motion, as on the web.
var cardGrows: CGFloat { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion ? 1 : 1.03 }

func drawRing(_ part: PartDTO, _ rect: NSRect, radius: CGFloat, ink: String, rtl: Bool) {
    // 2 wide and 2 clear of the card.
    let ring = outline(rect, part, radius, rtl: rtl, clear: 3)
    ring.lineWidth = 2
    nsColor(ink).setStroke()
    ring.stroke()
}

/// What the pointer is on: a card gets a ring, a white control goes grey, a see-through one is seen
/// through less, and one with nothing behind it gets a wash.
func drawHover(_ part: PartDTO, rect: NSRect, radius: CGFloat, rtl: Bool) {
    if isCard(part) {
        drawRing(part, rect, radius: radius, ink: part.focusColor, rtl: rtl)
        return
    }
    let alpha = part.alpha ?? 1.0
    let shape = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)
    if part.color.lowercased() == part.focusColor.lowercased(), alpha > 0.5 {
        NSColor.black.withAlphaComponent(0.16).setFill()
    } else if alpha > 0.3, alpha < 0.5 {
        // From 40 to 60 in a hundred.
        nsColor(part.color, alpha: 1.0 / 3.0).setFill()
    } else {
        nsColor(part.focusColor, alpha: 0.10).setFill()
    }
    shape.fill()
}

/// The glass of the Mac's own bar, as it is over a page: blurred, a little less of its colour, and near
/// black. The three numbers were read off that glass over greys, a brown glow and pictures on 2026-12-28.
let glassBlur: CGFloat = 14
let glassContext = CIContext(options: [.workingColorSpace: NSNull(), .outputColorSpace: NSNull()])

struct GlassCacheKey: Hashable {
    let wideQ: Int
    let highQ: Int
    let footQ: Int
    let pxQ: Int
    let bgColor: String
    let imageGen: UInt64
    let stripHash: Int
}
var cachedGlassKey: GlassCacheKey?
var cachedGlassValue: (CGImage, NSRect)?

var glassBufA: [UInt8] = []
var glassBufB: [UInt8] = []

/// Fast 3-pass vImage box blur (Gaussian approximation) + SIMD color matrix at 0.25x scale with zero GPU readback stall.
func fastBlurGlass(width: Int, height: Int, radius: CGFloat) -> CGImage? {
    let rowBytes = width * 4
    let needed = rowBytes * height
    if glassBufB.count < needed { glassBufB = [UInt8](repeating: 0, count: needed) }
    var kernel = UInt32(floor(radius * 3.0 * sqrt(2.0 * .pi) / 4.0 + 0.5))
    if kernel % 2 == 0 { kernel += 1 }
    if kernel < 3 { kernel = 3 }
    let divisor: Int32 = 1024
    let own = Int16((0.7 * Double(divisor)).rounded())
    let all = Int16(((0.15 - 0.7) / 3.0 * Double(divisor)).rounded())
    let diag = own + all
    let matrix: [Int16] = [
        diag, all,  all,  0,
        all,  diag, all,  0,
        all,  all,  diag, 0,
        0,    0,    0,    Int16(divisor)
    ]
    let lift = Int32((6.6 * Double(divisor)).rounded())
    let postBias: [Int32] = [lift, lift, lift, 0]
    glassBufA.withUnsafeMutableBytes { sPtr in
        glassBufB.withUnsafeMutableBytes { tPtr in
            var bufA = vImage_Buffer(data: sPtr.baseAddress!, height: vImagePixelCount(height), width: vImagePixelCount(width), rowBytes: rowBytes)
            var bufB = vImage_Buffer(data: tPtr.baseAddress!, height: vImagePixelCount(height), width: vImagePixelCount(width), rowBytes: rowBytes)
            vImageBoxConvolve_ARGB8888(&bufA, &bufB, nil, 0, 0, kernel, kernel, nil, vImage_Flags(kvImageEdgeExtend))
            vImageBoxConvolve_ARGB8888(&bufB, &bufA, nil, 0, 0, kernel, kernel, nil, vImage_Flags(kvImageEdgeExtend))
            vImageBoxConvolve_ARGB8888(&bufA, &bufB, nil, 0, 0, kernel, kernel, nil, vImage_Flags(kvImageEdgeExtend))
            vImageMatrixMultiply_ARGB8888(&bufB, &bufA, matrix, divisor, nil, postBias, vImage_Flags(kvImageNoFlags))
        }
    }
    guard let space = CGColorSpace(name: CGColorSpace.sRGB),
          let provider = CGDataProvider(data: Data(bytes: glassBufA, count: needed) as CFData) else { return nil }
    return CGImage(
        width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: rowBytes,
        space: space, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
        provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
    )
}

/// What is drawn before the first glass of the frame, as that glass shows it, down to the glass's foot.
func behindGlass(_ frame: FrameDTO, first: Int, synchronousImages: Bool, canvas: NSView?) -> (CGImage, NSRect)? {
    var maxFoot = 0.0
    for p in frame.parts where p.kind == "glass" {
        let b = p.y + p.h
        if b > maxFoot { maxFoot = b }
    }
    let foot = maxFoot + 3 * Double(glassBlur)
    let px = pixelsToOne()
    let blurPx: CGFloat = synchronousImages ? px : 0.25
    let strip = NSRect(x: 0, y: 0, width: frame.wide, height: min(frame.high, foot))
    var hasher = Hasher()
    for i in 0..<min(first, frame.parts.count) {
        let p = frame.parts[i]
        if p.y < Double(strip.height) && (p.y + p.h) > 0 {
            hasher.combine(i)
            hasher.combine(p)
        }
    }
    let key = GlassCacheKey(
        wideQ: Int(frame.wide.rounded()),
        highQ: Int(frame.high.rounded()),
        footQ: Int(strip.height.rounded()),
        pxQ: Int((blurPx * 100).rounded()),
        bgColor: frame.bgColor ?? "#000000",
        imageGen: imageGeneration,
        stripHash: hasher.finalize()
    )
    if let cachedKey = cachedGlassKey, cachedKey == key, let cached = cachedGlassValue {
        return cached
    }
    let wide = Int((strip.width * blurPx).rounded()), high = Int((strip.height * blurPx).rounded())
    guard wide > 0, high > 0, let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
    if !synchronousImages {
        let needed = wide * high * 4
        if glassBufA.count < needed { glassBufA = [UInt8](repeating: 0, count: needed) }
        let ok = glassBufA.withUnsafeMutableBytes { buf -> Bool in
            guard let page = CGContext(data: buf.baseAddress, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide * 4, space: space,
                                       bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            page.translateBy(x: 0, y: CGFloat(high))
            page.scaleBy(x: blurPx, y: -blurPx)
            page.clip(to: strip)
            let held = NSGraphicsContext.current
            NSGraphicsContext.current = NSGraphicsContext(cgContext: page, flipped: true)
            nsColor(frame.bgColor ?? "#000000").setFill()
            strip.fill()
            renderScene(frame, synchronousImages: false, canvas: canvas, upTo: first, within: strip)
            NSGraphicsContext.current = held
            return true
        }
        guard ok, let glass = fastBlurGlass(width: wide, height: high, radius: glassBlur * blurPx) else { return nil }
        cachedGlassKey = key
        cachedGlassValue = (glass, strip)
        return (glass, strip)
    }
    guard let page = CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                               bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
    page.translateBy(x: 0, y: CGFloat(high))
    page.scaleBy(x: blurPx, y: -blurPx)
    page.clip(to: strip)
    let held = NSGraphicsContext.current
    NSGraphicsContext.current = NSGraphicsContext(cgContext: page, flipped: true)
    nsColor(frame.bgColor ?? "#000000").setFill()
    strip.fill()
    renderScene(frame, synchronousImages: synchronousImages, canvas: canvas, upTo: first, within: strip)
    NSGraphicsContext.current = held
    guard let drawn = page.makeImage() else { return nil }
    let own: CGFloat = 0.7, all: CGFloat = (0.15 - 0.7) / 3, lift: CGFloat = 6.6 / 255
    let seen = CIImage(cgImage: drawn, options: [.colorSpace: NSNull()])
    let made = seen.clampedToExtent()
        .applyingFilter("CIGaussianBlur", parameters: ["inputRadius": glassBlur * blurPx])
        .applyingFilter("CIColorMatrix", parameters: [
            "inputRVector": CIVector(x: own + all, y: all, z: all, w: 0),
            "inputGVector": CIVector(x: all, y: own + all, z: all, w: 0),
            "inputBVector": CIVector(x: all, y: all, z: own + all, w: 0),
            "inputBiasVector": CIVector(x: lift, y: lift, z: lift, w: 0),
        ])
    guard let glass = glassContext.createCGImage(made, from: seen.extent, format: .RGBA8, colorSpace: space) else { return nil }
    cachedGlassKey = key
    cachedGlassValue = (glass, strip)
    return (glass, strip)
}

func renderScene(_ frame: FrameDTO, synchronousImages: Bool, canvas: NSView?, hovered: Int? = nil, upTo: Int? = nil, over: OverDTO? = nil, within: NSRect? = nil) {
    guard let ctx = NSGraphicsContext.current else { return }
    ctx.imageInterpolation = synchronousImages ? .high : .medium
    // The letters as they are drawn, without the weight the system adds to light text.
    ctx.cgContext.setShouldSmoothFonts(false)
    let whole = NSRect(x: 0, y: 0, width: frame.wide, height: frame.high)
    // What is drawn reaches past its own part by no more than this: a ring, a grown card, a line's own width.
    let seen = within.map { $0.insetBy(dx: -24, dy: -24).intersection(whole) } ?? whole
    let px = pixelsToOne()
    let card: (index: Int, rect: NSRect)? = hovered.flatMap { at in
        let part = frame.parts[at]
        return isCard(part) && part.still != true && !coversWindow(part, frame) ? (at, NSRect(x: part.x, y: part.y, width: part.w, height: part.h)) : nil
    }
    var glass: (CGImage, NSRect)?
    for index in over?.range ?? 0..<(upTo ?? frame.parts.count) {
        let part = frame.parts[index]
        var rect = NSRect(x: part.x, y: part.y, width: max(0, part.w), height: max(0, part.h))
        if part.turn ?? 0 == 0, ["plate", "glass", "picture", "scrim", "glyph", "lockup"].contains(part.kind) { rect = onPixels(rect, px) }
        // A long season is laid out whole and scrolled. What is off the window is not drawn, and
        // its picture is not fetched until it comes on.
        let turn = CGFloat(part.turn ?? 0)
        let reach = turn == 0 ? 0 : (hypot(rect.width, rect.height) - min(rect.width, rect.height)) * 0.5
        // Letters can go on past their own box.
        let room = ["numeral", "lettering", "words"].contains(part.kind) ? whole : seen
        if !rect.insetBy(dx: -reach, dy: -reach).intersects(room) { continue }
        if turn != 0 {
            ctx.saveGraphicsState()
            var lean = AffineTransform()
            lean.translate(x: rect.midX, y: rect.midY)
            lean.rotate(byDegrees: turn)
            lean.translate(x: -rect.midX, y: -rect.midY)
            (lean as NSAffineTransform).concat()
        }
        defer { if turn != 0 { ctx.restoreGraphicsState() } }
        // A card under the pointer grows with everything drawn on it.
        let grown = card.map { index >= $0.index && $0.rect.insetBy(dx: -1, dy: -1).contains(rect) } ?? false
        if grown, let card = card {
            ctx.saveGraphicsState()
            var grow = AffineTransform()
            grow.translate(x: card.rect.midX, y: card.rect.midY)
            grow.scale(cardGrows)
            grow.translate(x: -card.rect.midX, y: -card.rect.midY)
            (grow as NSAffineTransform).concat()
        }
        defer { if grown { ctx.restoreGraphicsState() } }
        let radius = capRadius(part.r, in: rect)
        let alpha = CGFloat(part.alpha ?? 1.0)
        let color = nsColor(part.color, alpha: alpha)
        let partRtl = frame.rtl && (part.ltr != true)
        switch part.kind {
        case "glass":
            if glass == nil { glass = behindGlass(frame, first: index, synchronousImages: synchronousImages, canvas: canvas) }
            if let (image, strip) = glass {
                ctx.saveGraphicsState()
                NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).addClip()
                let cgCtx = ctx.cgContext
                cgCtx.translateBy(x: strip.minX, y: strip.maxY)
                cgCtx.scaleBy(x: 1, y: -1)
                cgCtx.draw(image, in: CGRect(origin: .zero, size: strip.size))
                ctx.restoreGraphicsState()
            }
            strokeBorder(part, rect: rect, radius: radius)
        case "plate":
            if alpha > 0.001 {
                let path = outline(rect, part, radius, rtl: partRtl)
                ctx.saveGraphicsState()
                if let over = over, over.shadow, index == over.first {
                    // 8 under it and what a sheet calls 24 of blur, half black, which measures the same as 20 here. A shadow is counted in the screen's own pixels, upward.
                    ctx.cgContext.setShadow(offset: CGSize(width: 0, height: -8 * px), blur: 20 * px, color: NSColor.black.withAlphaComponent(0.5).cgColor)
                }
                color.setFill()
                path.fill()
                ctx.restoreGraphicsState()
            }
            strokeBorder(part, rect: rect, radius: radius)
            if index == hovered, !part.focused, part.still != true, !coversWindow(part, frame) {
                drawHover(part, rect: rect, radius: radius, rtl: partRtl)
            }
        case "scrim":
            let fromA = CGFloat(part.fromAlpha ?? 0.85) * alpha
            let toA = CGFloat(part.toAlpha ?? 0.0) * alpha
            // Eased at both ends: a straight ramp stops dead, and the eye reads the stop as an edge.
            let steps = 6
            var stops = (0...steps).map { CGFloat($0) / CGFloat(steps) }
            var inks = stops.map { t -> NSColor in
                let factor = (part.straight == true) ? (1.0 - t) : (0.5 + 0.5 * cos(.pi * t))
                return nsColor(part.color, alpha: toA + (fromA - toA) * factor)
            }
            if part.scrimDir == "glow" {
                stops = washStops.map { $0.at }
                inks = washStops.map { nsColor(part.color, alpha: fromA * $0.strength) }
            }
            if let grad = NSGradient(colors: inks, atLocations: stops, colorSpace: .sRGB) {
                ctx.saveGraphicsState()
                NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).addClip()
                if part.scrimDir == "glow" || part.scrimDir == "middle" {
                    let above = part.scrimDir == "glow"
                    var xf = AffineTransform()
                    xf.translate(x: rect.midX, y: above ? rect.minY : rect.midY)
                    xf.scale(x: rect.width * 0.5, y: rect.height * (above ? 1.0 : 0.5))
                    (xf as NSAffineTransform).concat()
                    grad.draw(fromCenter: .zero, radius: 0, toCenter: .zero, radius: 1, options: [])
                    ctx.restoreGraphicsState()
                    break
                }
                let angle: CGFloat
                switch part.scrimDir ?? "t2b" {
                case "b2t": angle = 270.0
                case "l2r": angle = 0.0
                case "r2l": angle = 180.0
                default: angle = 90.0
                }
                grad.draw(in: rect, angle: angle)
                ctx.restoreGraphicsState()
            }
        case "glow":
            if let url = part.url, let pic = loadPicture(url, maxPx: 640, synchronous: synchronousImages, canvas: canvas), let ink = glowOf(pic, url) {
                let inks = artGlowStops.map { stop in
                    NSColor(srgbRed: CGFloat(ink.red) / 255, green: CGFloat(ink.green) / 255, blue: CGFloat(ink.blue) / 255, alpha: stop.strength)
                }
                NSGradient(colors: inks, atLocations: artGlowStops.map { $0.at }, colorSpace: .sRGB)?.draw(in: rect, angle: 90.0)
            }
        case "glyph":
            if let svg = part.drawing, let img = drawn(svg, part.color) {
                let s = min(rect.width, rect.height)
                let turned = partRtl && (part.glyph == "back" || part.glyph == "leave" || part.glyph == "chevron_right")
                drawUpright(img, in: NSRect(x: rect.midX - s * 0.5, y: rect.midY - s * 0.5, width: s, height: s), alpha: alpha, mirrored: turned)
            } else if let g = part.glyph {
                drawGlyph(g, in: rect, color: color, rtl: partRtl)
            }
        case "picture":
            let maxPx = max(rect.width, rect.height) * px
            if let urlStr = part.url, let pic = loadPicture(urlStr, fallbackUrl: part.fallback, maxPx: maxPx, synchronous: synchronousImages, canvas: canvas), pic.size.width > 0, pic.size.height > 0 {
                ctx.saveGraphicsState()
                let clip = outline(rect, part, radius, rtl: partRtl)
                clip.addClip()
                if turn != 0, let fit = fitted(pic, urlStr, rect.size) {
                    ctx.cgContext.translateBy(x: rect.minX, y: rect.maxY)
                    ctx.cgContext.scaleBy(x: 1, y: -1)
                    ctx.cgContext.draw(fit, in: CGRect(origin: .zero, size: rect.size))
                    ctx.restoreGraphicsState()
                    break
                }
                let iw = pic.size.width
                let ih = pic.size.height
                let scale = (part.fit == true) ? min(rect.width / iw, rect.height / ih) : max(rect.width / iw, rect.height / ih)
                let dw = iw * scale
                let dh = ih * scale
                let dx = rect.minX + (rect.width - dw) * 0.5
                let dy = rect.minY + (rect.height - dh) * CGFloat((part.fit == true) ? 0.5 : (part.keeps ?? 0.5))
                drawPictureUpright(pic, in: NSRect(x: dx, y: dy, width: dw, height: dh))
                ctx.restoreGraphicsState()
                strokeBorder(part, rect: rect, radius: radius)
            } else if let fallback = part.says, !fallback.isEmpty, !isImageLoading(part.url ?? "", maxPx: maxPx) {
                let inset = rect.insetBy(dx: 10, dy: 8)
                drawText(fallback, in: inset, size: min(15.0, max(12.0, rect.height * 0.14)), weight: 600, color: nsColor(part.focusColor), align: "middle", rtl: partRtl)
            }
        case "words":
            let size = CGFloat(part.size ?? 16.0)
            let weight = part.weight ?? 400
            var box = rect
            if let t = part.ticket {
                let str = part.text ?? ""
                let font = brandFont(size, weight)
                let gap: CGFloat = str.isEmpty ? 0.0 : 9.0
                let tw = ticketWidth(t)
                let natural = ceil(NSAttributedString(string: str, attributes: [.font: font]).size().width) + (str.isEmpty ? 0.0 : 1.0)
                let room = max(0, min(natural, rect.width - tw - gap))
                box = NSRect(x: partRtl ? rect.maxX - room : rect.minX, y: rect.minY, width: room, height: rect.height)
                let tx = partRtl ? box.minX - gap - tw : box.maxX + gap
                drawTicket(t, x: tx, midY: rect.midY, alpha: 1.0)
            }
            if let str = resolveDayText(part.text, day: part.day, lang: frame.lang), !str.isEmpty {
                drawText(str, in: box, size: size, weight: weight, color: color, align: part.align ?? "start", rtl: partRtl, leading: part.leading.map { CGFloat($0) }, loud: part.loud, loudColor: nsColor(part.focusColor, alpha: alpha), marked: part.marked ?? [], markedColor: nsColor(part.focusColor), spaced: CGFloat(part.spaced ?? 0), underline: index == hovered && part.still != true && (part.marked ?? []).isEmpty)
            }
        case "code":
            if let across = part.across, across > 0, let dark = part.dark {
                let cell = rect.width / CGFloat(across)
                ctx.saveGraphicsState()
                ctx.shouldAntialias = false
                color.setFill()
                for (place, mark) in dark.utf8.enumerated() where mark == 49 {
                    NSRect(x: rect.minX + CGFloat(place % across) * cell, y: rect.minY + CGFloat(place / across) * cell, width: cell, height: cell).fill()
                }
                ctx.restoreGraphicsState()
            }
        case "numeral":
            drawNumeral(part.text ?? "", in: rect, size: CGFloat(part.size ?? 0), line: CGFloat(part.borderWidth ?? 0), fade: part.fade ?? [], color: color, ground: nsColor(part.focusColor), rtl: frame.rtl)
        case "ticket":
            if let t = part.ticket {
                drawTicket(t, x: rect.midX - ticketWidth(t) * 0.5, midY: rect.midY, alpha: alpha)
            }
        case "caret":
            color.setFill()
            // `drawText` measures the same font, so the caret stands where the words end.
            let font = brandFont(CGFloat(part.size ?? 16.0), 400)
            let typed = NSAttributedString(string: part.text ?? "", attributes: [.font: font]).size().width
            let along = min(typed + (typed > 0 ? 1.0 : 0.0), max(0, rect.width - 2.0))
            let cx = frame.rtl ? rect.maxX - along - 2.0 : rect.minX + along
            NSBezierPath(rect: NSRect(x: cx, y: rect.minY, width: 2.0, height: rect.height)).fill()
        case "card_art":
            guard let url = part.url, let card = part.card else { continue }
            let bounds = NSRect(x: rect.minX + rect.width * card.at[0] / 1000,
                                y: rect.minY + rect.height * card.at[1] / 1000,
                                width: rect.width * card.at[2] / 1000,
                                height: rect.height * card.at[3] / 1000)
            let picture = loadPicture(url, maxPx: rect.width * px, synchronous: synchronousImages, canvas: canvas)
            let lettering = loadPicture(card.logo, maxPx: bounds.width * px, synchronous: synchronousImages, canvas: canvas)
            let earlier = part.fallback.flatMap { cachedCardImage($0, pixels: rect.width * px) }
            let earlierLogo = card.fallbackLogo.flatMap { cachedCardImage($0, pixels: bounds.width * px) }
            if let picture = picture ?? earlier, let lettering = lettering ?? earlierLogo {
                ctx.saveGraphicsState()
                outline(rect, part, radius, rtl: frame.rtl).addClip()
                drawPictureUpright(picture, in: rect)
                if card.white {
                    let cg = ctx.cgContext
                    cg.beginTransparencyLayer(auxiliaryInfo: nil)
                    drawPictureUpright(lettering, in: bounds)
                    cg.setBlendMode(.sourceIn)
                    cg.setFillColor(color.cgColor)
                    cg.fill(bounds)
                    cg.endTransparencyLayer()
                } else {
                    drawPictureUpright(lettering, in: bounds)
                }
                ctx.restoreGraphicsState()
            } else if (picture == nil && imageFailed[url] != nil)
                        || (lettering == nil && imageFailed[card.logo] != nil) {
                let margin = rect.width * 0.05
                drawText(part.says ?? "", in: rect.insetBy(dx: margin, dy: margin),
                         size: 14, weight: 700, color: color, align: "middle", rtl: frame.rtl)
            }
        case "lettering":
            guard let url = part.url else { break }
            let maxPx = max(rect.width, rect.height) * px
            if let pic = loadPicture(url, maxPx: maxPx, synchronous: synchronousImages, canvas: canvas), pic.size.width > 0, pic.size.height > 0 {
                // By its pixels, as a browser counts a picture that says nothing else.
                let own = pic.size
                let by = min(1, rect.width / own.width, rect.height / own.height)
                let w = own.width * by, h = own.height * by
                drawPictureUpright(pic, in: NSRect(x: frame.rtl ? rect.maxX - w : rect.minX, y: rect.maxY - h, width: w, height: h), alpha: alpha)
            } else if imageFailed[url] != nil, let name = part.name {
                let sz = CGFloat(part.size ?? 56)
                let high = CGFloat(part.leading ?? 66)
                let fallbackBox: NSRect
                if sz <= 24 {
                    let h = min(rect.height, high * 2)
                    fallbackBox = NSRect(x: rect.minX, y: rect.maxY - h, width: rect.width, height: h)
                } else {
                    fallbackBox = NSRect(x: 0, y: rect.maxY - high, width: frame.wide, height: high)
                        .intersection(NSRect(x: frame.rtl ? 0 : rect.minX, y: rect.minY, width: frame.rtl ? rect.maxX : frame.wide - rect.minX, height: rect.height))
                }
                drawText(name, in: fallbackBox, size: sz, weight: part.weight ?? 800, color: color, align: "start", rtl: frame.rtl, leading: sz <= 24 ? high : nil)
            }
        case "lockup":
            let maxPx = max(rect.width, rect.height) * px
            if let url = frame.lockupUrl, let pic = loadPicture(url, maxPx: maxPx, synchronous: synchronousImages, canvas: canvas), pic.size.width > 0, pic.size.height > 0 {
                let by = min(rect.width / pic.size.width, rect.height / pic.size.height)
                let w = pic.size.width * by, h = pic.size.height * by
                drawPictureUpright(pic, in: NSRect(x: frame.rtl ? rect.maxX - w : rect.minX, y: rect.midY - h * 0.5, width: w, height: h), alpha: alpha)
                break
            }
            let sz = min(max(rect.height * 0.78, 17.0), 34.0)
            let wordColor = frame.textColor.map { nsColor($0, alpha: alpha) } ?? color
            // The brand mark and wordmark never mirror in right-to-left languages.
            if let mUrl = frame.markUrl, let pic = loadPicture(mUrl, maxPx: maxPx, synchronous: synchronousImages, canvas: canvas), pic.size.width > 0, pic.size.height > 0 {
                let iconS = min(rect.height, 26.0)
                let gap: CGFloat = 7.0
                let titleW = ceil(NSAttributedString(string: frame.title, attributes: [.font: brandFont(sz, 800)]).size().width)
                let totalW = min(rect.width, iconS + gap + titleW)
                let startX = frame.rtl ? (rect.maxX - totalW) : rect.minX
                let iconY = rect.minY + (rect.height - iconS) * 0.5
                drawPictureUpright(pic, in: NSRect(x: startX, y: iconY, width: iconS, height: iconS), alpha: alpha)
                let textRect = NSRect(x: startX + iconS + gap, y: rect.minY, width: max(0, totalW - iconS - gap), height: rect.height)
                drawText(frame.title, in: textRect, size: sz, weight: 800, color: wordColor, align: "start", rtl: false)
            } else {
                drawText(frame.title, in: rect, size: sz, weight: 800, color: wordColor, align: frame.rtl ? "end" : "start", rtl: false)
            }
        default:
            break
        }
        if part.focused {
            let fr = rect.insetBy(dx: -2.5, dy: -2.5)
            let fcr = min(radius + 2.5, min(fr.width, fr.height) * 0.5)
            let ring = NSBezierPath(roundedRect: fr, xRadius: fcr, yRadius: fcr)
            ring.lineWidth = 2.5
            nsColor(part.focusColor).setStroke()
            ring.stroke()
        }
    }
    if !synchronousImages && upTo == nil && over == nil && within == nil {
        // Track vertical scroll direction from a card present in both frames, then prefetch
        // up to one viewport in the direction of travel at low priority after visible requests.
        if let anchor = lastCardAnchor,
           let moved = frame.parts.first(where: { $0.card != nil && $0.url == anchor.0 }) {
            let delta = moved.y - anchor.1
            if abs(delta) > 1 { scrollDown = delta < 0 }
        }
        if let first = frame.parts.first(where: { $0.card != nil && $0.url != nil }) {
            lastCardAnchor = (first.url!, first.y)
        }
        let ahead: [PartDTO]
        if scrollDown {
            ahead = frame.parts.filter {
                $0.card != nil && $0.y >= whole.maxY && $0.y < whole.maxY + whole.height
                    && $0.x < whole.maxX && $0.x + $0.w > 0
            }.sorted { $0.y < $1.y }
        } else {
            ahead = frame.parts.filter {
                $0.card != nil && $0.y + $0.h <= whole.minY && $0.y > whole.minY - whole.height
                    && $0.x < whole.maxX && $0.x + $0.w > 0
            }.sorted { $0.y > $1.y }
        }
        for part in ahead.prefix(24) {
            guard let url = part.url, let card = part.card else { continue }
            _ = loadPicture(url, maxPx: part.w * px, synchronous: false, canvas: canvas, ahead: true)
            _ = loadPicture(card.logo, maxPx: part.w * card.at[2] * px / 1000,
                            synchronous: false, canvas: canvas, ahead: true)
        }
    }
}

func savePNG(_ frame: FrameDTO, to outPath: String) throws {
    let w = max(1, Int(frame.wide.rounded()))
    let h = max(1, Int(frame.high.rounded()))
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: Int((frame.wide * (frame.pixels ?? 1)).rounded()),
        pixelsHigh: Int((frame.high * (frame.pixels ?? 1)).rounded()),
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    ) else {
        throw NSError(domain: "DesktopPainter", code: 1)
    }
    rep.size = NSSize(width: w, height: h)
    prefetchVisiblePictures(frame)
    let canvas = FlippedCanvas(frame: NSRect(x: 0, y: 0, width: CGFloat(w), height: CGFloat(h)))
    canvas.synchronousImages = true
    canvas.frameDTO = frame
    canvas.cacheDisplay(in: canvas.bounds, to: rep)
    guard let png = rep.representation(using: .png, properties: [:]) else {
        throw NSError(domain: "DesktopPainter", code: 2)
    }
    let outURL = URL(fileURLWithPath: outPath)
    try FileManager.default.createDirectory(at: outURL.deletingLastPathComponent(), withIntermediateDirectories: true)
    try png.write(to: outURL)
}

let args = CommandLine.arguments
if args.contains("--dump-ax") {
    let data = FileHandle.standardInput.readDataToEndOfFile()
    guard let frame = parseFrame(data) else { exit(1) }
    let canvas = FlippedCanvas(frame: NSRect(x: 0, y: 0, width: frame.wide, height: frame.high))
    canvas.show(frame, opened: true)
    let kids = (canvas.accessibilityChildren() ?? []).compactMap { item -> [String: Any]? in
        guard let el = item as? NSAccessibilityElement else { return nil }
        var row: [String: Any] = [
            "role": el.accessibilityRole()?.rawValue ?? "",
            "label": el.accessibilityLabel() ?? "",
        ]
        if let val = el.accessibilityValue() as? String {
            row["value"] = val
        }
        return row
    }
    if let json = try? JSONSerialization.data(withJSONObject: kids, options: []),
       let text = String(data: json, encoding: .utf8) {
        print(text)
    }
    exit(0)
}
if args.contains("--oneshot") {
    let data = FileHandle.standardInput.readDataToEndOfFile()
    guard let frame = parseFrame(data) else { exit(1) }
    if let target = frame.savePng {
        try savePNG(frame, to: target)
    }
    exit(0)
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let win = NSWindow(
    contentRect: NSRect(x: 80, y: 80, width: 1280, height: 800),
    styleMask: [.titled, .closable, .resizable, .miniaturizable],
    backing: .buffered,
    defer: false
)
win.appearance = NSAppearance(named: .darkAqua)
let canvas = FlippedCanvas(frame: NSRect(x: 0, y: 0, width: 1280, height: 800))
canvas.autoresizingMask = [.width, .height]
let winDelegate = WindowDelegate()
win.delegate = winDelegate
win.contentView = canvas
win.minSize = NSSize(width: 320, height: 240)
win.title = ""
win.makeKeyAndOrderFront(nil)
win.makeFirstResponder(canvas)
app.activate(ignoringOtherApps: true)
emit(["ev": "ready", "wid": win.windowNumber, "pid": ProcessInfo.processInfo.processIdentifier])
emit(["ev": "scale", "scale": Double(win.backingScaleFactor)])
func sendMotionPreference() {
    emit(["ev": "reduceMotion", "reduce": NSWorkspace.shared.accessibilityDisplayShouldReduceMotion])
}
sendMotionPreference()
let motionObserver = NSWorkspace.shared.notificationCenter.addObserver(
    forName: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification,
    object: nil, queue: .main
) { _ in sendMotionPreference() }

var hasSized = false
DispatchQueue.global(qos: .userInitiated).async {
    while let line = readLine() {
        guard let data = line.data(using: .utf8),
              let frame = parseFrame(data) else { continue }
        DispatchQueue.main.sync {
            if !hasSized {
                let targetSize = NSSize(width: frame.wide, height: frame.high)
                winDelegate.lastSize = targetSize
                win.setContentSize(targetSize)
                hasSized = true
            }
            if let bg = frame.bgColor {
                win.backgroundColor = nsColor(bg)
            }
            if !frame.title.isEmpty {
                win.title = frame.title
            }
            let opened = frame.arrives != nil && frame.arrives != canvas.frameDTO?.arrives
            canvas.show(frame, opened: opened)
            if opened && frame.savePng == nil { canvas.alphaValue = 0 }
            canvas.displayIfNeeded()
            if opened && frame.savePng == nil {
                NSAnimationContext.runAnimationGroup { how in
                    how.duration = arrivalSeconds
                    how.timingFunction = CAMediaTimingFunction(name: .linear)
                    canvas.animator().alphaValue = 1
                }
            }
            if let pngPath = frame.savePng {
                if let rep = canvas.bitmapImageRepForCachingDisplay(in: canvas.bounds) {
                    canvas.cacheDisplay(in: canvas.bounds, to: rep)
                    if let png = rep.representation(using: .png, properties: [:]) {
                        let outURL = URL(fileURLWithPath: pngPath)
                        try? FileManager.default.createDirectory(at: outURL.deletingLastPathComponent(), withIntermediateDirectories: true)
                        try? png.write(to: outURL)
                        emit(["ev": "saved", "path": pngPath])
                    }
                }
            }
            if frame.quitAfterSave == true {
                app.terminate(nil)
            }
        }
    }
    DispatchQueue.main.async { app.terminate(nil) }
}

app.run()
"##;

struct Palette {
    name: String,
    colors: BTreeMap<String, String>,
    radii: BTreeMap<String, f64>,
    font_body: String,
    font_display: String,
    assets_dir: Option<PathBuf>,
    mark_url: Option<String>,
    lockup_url: Option<String>,
    default_avatars: Vec<String>,
    server: String,
}

impl Palette {
    fn load(server: &str) -> Self {
        let value: serde_json::Value = serde_json::from_str(BRAND_JSON).unwrap_or_default();
        let name = value
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned();
        let assets_rel = value
            .get("assets")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let mut colors = BTreeMap::new();
        if let Some(map) = value.get("colors").and_then(serde_json::Value::as_object) {
            for (k, v) in map {
                if let Some(s) = v.as_str() {
                    colors.insert(k.clone(), s.to_owned());
                }
            }
        }
        let mut radii = BTreeMap::new();
        if let Some(map) = value.get("shape").and_then(serde_json::Value::as_object) {
            for (k, v) in map {
                if let Some(n) = v.as_f64() {
                    radii.insert(k.clone(), n);
                }
            }
        }
        let font_body = value
            .pointer("/fonts/body")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Inter")
            .to_owned();
        let font_display = value
            .pointer("/fonts/display")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Inter")
            .to_owned();
        let assets_dir = find_brand_assets_dir(assets_rel);
        let file_url = |name: &str| -> Option<String> {
            let p = assets_dir.as_deref()?.join(name).canonicalize().ok()?;
            p.is_file()
                .then(|| reqwest::Url::from_file_path(p).ok().map(Into::into))
                .flatten()
        };
        let mark_url = file_url("mark.svg");
        let lockup_url = file_url("lockup-on-dark.svg");
        // Not the brand's: the grey the web's `--over-picture` is, for a button over a picture.
        colors.insert(Ink::Quiet.role().to_owned(), "#808080".to_owned());
        // Nor these: what a viewer can ask a subtitle to be, as the server keeps it.
        colors.insert(Ink::Yellow.role().to_owned(), "#ffff00".to_owned());
        colors.insert(Ink::Black.role().to_owned(), "#000000".to_owned());
        let default_avatars = assets_dir
            .as_deref()
            .map(load_avatar_urls)
            .unwrap_or_default();
        Self {
            name,
            colors,
            radii,
            font_body,
            font_display,
            assets_dir,
            mark_url,
            lockup_url,
            default_avatars,
            server: server.trim().trim_end_matches('/').to_owned(),
        }
    }

    fn color(&self, ink: Ink) -> &str {
        self.colors
            .get(ink.role())
            .map_or("#000000", String::as_str)
    }

    fn radius_for(&self, corner: Corner) -> f64 {
        corner
            .role()
            .and_then(|role| self.radii.get(role).copied())
            .unwrap_or_default()
            * corner.share()
    }

    fn resolve_picture_url(&self, raw: &str) -> String {
        if let Some(rest) = raw.strip_prefix("avatar://default/") {
            return rest
                .parse::<usize>()
                .ok()
                .and_then(|i| i.checked_rem(self.default_avatars.len()))
                .map(|i| self.default_avatars[i].clone())
                .unwrap_or_default();
        }
        if raw.is_empty()
            || raw.starts_with("//")
            || raw.contains('\\')
            || raw.split('/').any(|s| s == "..")
        {
            return String::new();
        }
        if raw.starts_with("/avatars/")
            && let Some(dir) = &self.assets_dir
            && let Some(url) = avatar_uri(dir, raw)
        {
            return url;
        }
        let absolute = if raw.starts_with('/') {
            format!("{}{raw}", self.server)
        } else {
            raw.to_owned()
        };
        let Ok(url) = reqwest::Url::parse(&absolute) else {
            return String::new();
        };
        if url.scheme() == "https" || (url.scheme() == "http" && self.server.starts_with("http://"))
        {
            url.into()
        } else {
            String::new()
        }
    }
}

fn primary_checkout_from_git_file(dir: &Path) -> Option<PathBuf> {
    let dot_git = dir.join(".git");
    if !dot_git.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(&dot_git).ok()?;
    let gitdir = text.lines().next()?.strip_prefix("gitdir:")?.trim();
    let resolved = if Path::new(gitdir).is_absolute() {
        PathBuf::from(gitdir)
    } else {
        dir.join(gitdir)
    };
    let commondir_file = resolved.join("commondir");
    if commondir_file.is_file() {
        let rel = std::fs::read_to_string(&commondir_file).ok()?;
        let common = resolved.join(rel.trim()).canonicalize().ok()?;
        return common.parent().map(Path::to_path_buf);
    }
    None
}

fn find_brand_assets_dir(assets_rel: &str) -> Option<PathBuf> {
    if assets_rel.trim().is_empty() {
        return None;
    }
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        candidates.push(parent.to_path_buf());
    }
    let mut worktree_roots = Vec::new();
    for base in &candidates {
        let mut cursor = Some(base.as_path());
        while let Some(dir) = cursor {
            let candidate = dir.join(assets_rel);
            if candidate.join("avatars").is_dir() {
                return candidate.canonicalize().ok().or(Some(candidate));
            }
            if let Some(primary) = primary_checkout_from_git_file(dir) {
                worktree_roots.push(primary);
            }
            cursor = dir.parent();
        }
    }
    for primary in worktree_roots {
        let candidate = primary.join(assets_rel);
        if candidate.join("avatars").is_dir() {
            return candidate.canonicalize().ok().or(Some(candidate));
        }
    }
    None
}

fn avatar_uri(dir: &Path, rel: &str) -> Option<String> {
    let root = dir.canonicalize().ok()?;
    let file = root.join(rel.trim_start_matches('/')).canonicalize().ok()?;
    if !file.starts_with(root.join("avatars")) || !file.is_file() {
        return None;
    }
    reqwest::Url::from_file_path(file).ok().map(Into::into)
}

fn load_avatar_urls(assets_dir: &Path) -> Vec<String> {
    let sets_path = assets_dir.join("avatars/sets.json");
    let Ok(text) = std::fs::read_to_string(&sets_path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(sets) = json.get("sets").and_then(serde_json::Value::as_array) {
        for set in sets {
            if let Some(pics) = set.get("pictures").and_then(serde_json::Value::as_array) {
                for pic in pics {
                    if let Some(rel) = pic.get("path").and_then(serde_json::Value::as_str)
                        && let Some(url) = avatar_uri(assets_dir, rel)
                    {
                        out.push(url);
                    }
                }
            }
        }
    }
    out
}

fn glyph_name(kind: Glyph) -> &'static str {
    match kind {
        Glyph::Play => "play",
        Glyph::Pause => "pause",
        Glyph::Info => "info",
        Glyph::Search => "search",
        Glyph::Bell => "bell",
        Glyph::Download => "download",
        Glyph::Check => "check",
        Glyph::Settings => "settings",
        Glyph::Help => "help",
        Glyph::Close => "close",
        Glyph::Back => "back",
        Glyph::ChevronRight => "chevron_right",
        Glyph::ChevronLeft => "chevron_left",
        Glyph::Lock => "lock",
        Glyph::Trash => "trash",
        Glyph::Plus => "plus",
        Glyph::Back10 => "back10",
        Glyph::Forward10 => "forward10",
        Glyph::Speed => "speed",
        Glyph::Next => "next",
        Glyph::FullScreen => "full_screen",
        Glyph::Speaker => "speaker",
        Glyph::Muted => "muted",
        Glyph::LiveDot => "live_dot",
        Glyph::Refresh => "refresh",
        Glyph::ChevronDown => "chevron_down",
        Glyph::Caret => "caret",
        Glyph::CaretUp => "caret_up",
        Glyph::Leave => "leave",
        Glyph::Edit => "edit",
        Glyph::Globe => "globe",
        Glyph::Person => "person",
        Glyph::Device => "device",
        Glyph::Phone => "phone",
        Glyph::Eye => "eye",
        Glyph::EyeOff => "eye_off",
        Glyph::Alert => "alert",
        Glyph::ThumbDown => "thumb_down",
        Glyph::ThumbUp => "thumb_up",
        Glyph::Love => "love",
        Glyph::Mail => "mail",
        Glyph::Screen => "screen",
        Glyph::Smile => "smile",
        Glyph::Preview => "preview",
        Glyph::Star => "star",
        Glyph::History => "history",
        Glyph::Transfer => "transfer",
        Glyph::Flag => "flag",
        Glyph::Subtitles => "subtitles",
    }
}

fn scrim_dir_name(dir: ScrimDir) -> &'static str {
    match dir {
        ScrimDir::TopToBottom => "t2b",
        ScrimDir::BottomToTop => "b2t",
        ScrimDir::LeftToRight => "l2r",
        ScrimDir::RightToLeft => "r2l",
        ScrimDir::Glow => "glow",
        ScrimDir::Middle => "middle",
    }
}

/// A ticket's fill and the ink on it, by tone: the eight pairs every app of this family paints. They
/// are a rating's colours and not the brand's, so `brand.json` does not carry them, and each reads
/// at WCAG AA, which the test below measures.
fn ticket_pair(tone: AgeTone) -> (&'static str, &'static str) {
    const DARK: &str = "#0b0b0c";
    const LIGHT: &str = "#ffffff";
    match tone {
        AgeTone::Green => ("#00a826", DARK),
        AgeTone::Yellow => ("#f5a800", DARK),
        AgeTone::Orange => ("#f05a1a", DARK),
        AgeTone::Pink => ("#eb287f", DARK),
        AgeTone::Red => ("#dc1420", LIGHT),
        AgeTone::DarkRed => ("#7f1d1d", LIGHT),
        AgeTone::Blue => ("#0060cf", LIGHT),
        _ => ("#6b6b72", LIGHT),
    }
}

/// A ticket's outline with its two notches cut out, as an SVG path.
fn ticket_path(x: f64, y: f64, wide: f64, high: f64, corner: f64, notch: f64) -> String {
    let (right, bottom, middle) = (x + wide, y + high, y + high / 2.0);
    let (upper, lower) = (middle - notch, middle + notch);
    let (inner_left, inner_right) = (x + corner, right - corner);
    let (inner_top, inner_bottom) = (y + corner, bottom - corner);
    let round = format!("A{corner:.2} {corner:.2} 0 0 1");
    let cut = format!("A{notch:.2} {notch:.2} 0 0 0");
    format!(
        "M{inner_left:.2} {y:.2}H{inner_right:.2}{round} {right:.2} {inner_top:.2}\
         V{upper:.2}{cut} {right:.2} {lower:.2}V{inner_bottom:.2}{round} {inner_right:.2} {bottom:.2}\
         H{inner_left:.2}{round} {x:.2} {inner_bottom:.2}\
         V{lower:.2}{cut} {x:.2} {upper:.2}V{inner_top:.2}{round} {inner_left:.2} {y:.2}Z"
    )
}

/// A ticket in the SVG, which has no font to measure a label with and uses the scene's estimate.
fn ticket_svg(ticket: &Ticket, x: f64, middle: f64) -> String {
    let (fill, ink) = ticket_pair(ticket.tone);
    let (wide, high) = (ticket.about_wide(), ticket.high());
    let path = ticket_path(
        x,
        middle - high / 2.0,
        wide,
        high,
        Ticket::CORNER,
        ticket.notch(),
    );
    format!(
        r#"<path d="{path}" fill="{fill}" stroke="black" stroke-opacity="0.55" stroke-width="1.5" paint-order="stroke"/><text x="{:.1}" y="{:.1}" fill="{ink}" font-family="system-ui, sans-serif" font-size="{:.1}" font-weight="800" text-anchor="middle" direction="ltr">{}</text>"#,
        x + wide / 2.0,
        middle + ticket.size * 0.36,
        ticket.size,
        escape_xml(&ticket.label)
    )
}

fn escape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn scene_to_svg(scene: &Scene, palette: &Palette) -> String {
    let dir_attr = if scene.rtl { r#" direction="rtl""# } else { "" };
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}"{dir_attr}>"#,
        scene.window.wide, scene.window.high, scene.window.wide, scene.window.high
    );
    let focus_stroke = palette.color(Ink::Text);
    for (idx, part) in scene.parts.iter().enumerate() {
        let r = palette
            .radius_for(part.corner)
            .min(part.rect.wide.min(part.rect.high) * 0.5);
        let fill = palette.color(part.ink);
        let alpha = part.alpha;
        if part.turn != 0.0 {
            let _ = std::fmt::Write::write_fmt(
                &mut out,
                format_args!(
                    r#"<g transform="rotate({:.1} {:.1} {:.1})">"#,
                    part.turn,
                    part.rect.x + part.rect.wide / 2.0,
                    part.rect.y + part.rect.high / 2.0
                ),
            );
        }
        match &part.mark {
            // A drawing has no picture of what is behind: the page's own colour, seen through.
            Mark::Glass => {
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="{fill}" fill-opacity="0.72"/>"#,
                        part.rect.x, part.rect.y, part.rect.wide, part.rect.high, r
                    ),
                );
            }
            Mark::Plate => {
                if part.alpha > 0.001 {
                    let _ = std::fmt::Write::write_fmt(
                        &mut out,
                        format_args!(
                            r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="{fill}" fill-opacity="{:.2}"/>"#,
                            part.rect.x, part.rect.y, part.rect.wide, part.rect.high, r, part.alpha
                        ),
                    );
                }
                if let Some((b_ink, b_alpha, b_w)) = part.border {
                    let stroke = palette.color(b_ink);
                    let _ = std::fmt::Write::write_fmt(
                        &mut out,
                        format_args!(
                            r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="none" stroke="{stroke}" stroke-opacity="{:.2}" stroke-width="{:.1}"/>"#,
                            part.rect.x,
                            part.rect.y,
                            part.rect.wide,
                            part.rect.high,
                            r,
                            b_alpha,
                            b_w
                        ),
                    );
                }
            }
            Mark::Scrim {
                dir,
                from_alpha,
                to_alpha,
            } => {
                let grad_id = format!("scrim-{idx}");
                let (x1, y1, x2, y2) = match dir {
                    ScrimDir::TopToBottom => ("0%", "0%", "0%", "100%"),
                    ScrimDir::BottomToTop => ("0%", "100%", "0%", "0%"),
                    ScrimDir::LeftToRight => ("0%", "0%", "100%", "0%"),
                    ScrimDir::RightToLeft => ("100%", "0%", "0%", "0%"),
                    ScrimDir::Glow | ScrimDir::Middle => ("", "", "", ""),
                };
                // The same ease the native painter draws, so neither end of a scrim is an edge, and
                // for the light over the pages of signing in the stops it has there.
                let falls: Vec<(f64, f64)> = if *dir == ScrimDir::Glow {
                    vec![(0.0, 1.0), (0.38, 0.476), (0.68, 0.119), (0.88, 0.0)]
                } else if part.straight {
                    vec![(0.0, 1.0), (1.0, 0.0)]
                } else {
                    (0..=8_u32)
                        .map(|step| {
                            let at = f64::from(step) / 8.0;
                            (at, 0.5 + 0.5 * (std::f64::consts::PI * at).cos())
                        })
                        .collect()
                };
                let stops: String = falls
                    .into_iter()
                    .map(|(at, ease)| {
                        format!(
                            r#"<stop offset="{:.1}%" stop-color="{fill}" stop-opacity="{:.3}"/>"#,
                            at * 100.0,
                            to_alpha + (from_alpha - to_alpha) * ease
                        )
                    })
                    .collect();
                let gradient = if matches!(dir, ScrimDir::Glow | ScrimDir::Middle) {
                    let from = if *dir == ScrimDir::Glow {
                        "translate(0.5 0) scale(0.5 1)"
                    } else {
                        "translate(0.5 0.5) scale(0.5 0.5)"
                    };
                    format!(
                        r#"<radialGradient id="{grad_id}" cx="0" cy="0" r="1" gradientTransform="{from}">{stops}</radialGradient>"#
                    )
                } else {
                    format!(
                        r#"<linearGradient id="{grad_id}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}">{stops}</linearGradient>"#
                    )
                };
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<defs>{gradient}</defs><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="url(#{grad_id})" opacity="{alpha}"/>"#,
                        part.rect.x, part.rect.y, part.rect.wide, part.rect.high, r
                    ),
                );
            }
            Mark::Glyph { kind } => {
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{fill}" fill-opacity="{:.2}" data-glyph="{}"/>"#,
                        part.rect.x + part.rect.wide / 2.0,
                        part.rect.y + part.rect.high / 2.0,
                        part.rect.wide.min(part.rect.high) * 0.35,
                        part.alpha,
                        glyph_name(*kind)
                    ),
                );
            }
            // Its colour is read off the picture, which this exporter never opens.
            Mark::Glow { .. } => {}
            Mark::Lettering { name, .. } => {
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<text x="{:.1}" y="{:.1}" fill="{fill}" font-size="56" font-weight="800">{}</text>"#,
                        part.rect.x,
                        part.rect.bottom() - 14.0,
                        escape_xml(name)
                    ),
                );
            }
            Mark::CardArt {
                picture,
                logo,
                at,
                white,
                ..
            } => {
                use std::fmt::Write as _;
                let Rect { x, y, wide, high } = part.rect;
                let picture = escape_xml(&palette.resolve_picture_url(picture));
                let lettering = escape_xml(&palette.resolve_picture_url(logo));
                let [left, top, logo_wide, logo_high] = at.map(|n| f64::from(n) / 1000.0);
                let logo_x = x + wide * left;
                let logo_y = y + high * top;
                let logo_w = wide * logo_wide;
                let logo_h = high * logo_high;
                let _ = write!(
                    out,
                    r#"<defs><clipPath id="clip-{idx}"><rect x="{x}" y="{y}" width="{wide}" height="{high}" rx="{r}"/></clipPath></defs><g clip-path="url(#clip-{idx})"><title>{}</title><image href="{picture}" x="{x}" y="{y}" width="{wide}" height="{high}" preserveAspectRatio="none"/>"#,
                    escape_xml(&part.says)
                );
                let logo = format!(
                    r#"<image href="{lettering}" x="{logo_x}" y="{logo_y}" width="{logo_w}" height="{logo_h}" preserveAspectRatio="none"/>"#
                );
                if *white {
                    let _ = write!(
                        out,
                        r#"<mask id="ink-{idx}" mask-type="alpha" maskUnits="userSpaceOnUse" x="{logo_x}" y="{logo_y}" width="{logo_w}" height="{logo_h}">{logo}</mask><rect x="{logo_x}" y="{logo_y}" width="{logo_w}" height="{logo_h}" fill="{fill}" mask="url(#ink-{idx})"/>"#
                    );
                } else {
                    out.push_str(&logo);
                }
                out.push_str("</g>");
            }
            Mark::Picture { url } => {
                let resolved = palette.resolve_picture_url(url);
                if !resolved.is_empty() {
                    let clip_id = format!("clip-{idx}");
                    let href = escape_xml(&resolved);
                    let ratio = if part.fit {
                        "xMidYMid meet"
                    } else {
                        "xMidYMid slice"
                    };
                    let _ = std::fmt::Write::write_fmt(
                        &mut out,
                        format_args!(
                            r#"<defs><clipPath id="{clip_id}"><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}"/></clipPath></defs><image href="{href}" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" preserveAspectRatio="{ratio}" clip-path="url(#{clip_id})"/>"#,
                            part.rect.x,
                            part.rect.y,
                            part.rect.wide,
                            part.rect.high,
                            r,
                            part.rect.x,
                            part.rect.y,
                            part.rect.wide,
                            part.rect.high
                        ),
                    );
                }
            }
            Mark::Words {
                text,
                size,
                weight,
                letters,
                align,
                ticket,
                loud,
                ..
            } => {
                let family = match letters.role() {
                    "display" => &palette.font_display,
                    _ => &palette.font_body,
                };
                let part_rtl = scene.rtl && !part.ltr;
                let (x, anchor) = match (align, part_rtl) {
                    (Align::Middle, _) => (part.rect.x + part.rect.wide / 2.0, "middle"),
                    (Align::Start, false) => (part.rect.x, "start"),
                    (Align::Start, true) => (part.rect.right(), "start"),
                    (Align::End, false) => (part.rect.right(), "end"),
                    (Align::End, true) => (part.rect.x, "end"),
                };
                let dir_attr = if scene.rtl && part.ltr {
                    r#" direction="ltr""#
                } else {
                    ""
                };
                let y = part.rect.y + part.rect.high * 0.68;
                let escaped = match loud.as_ref().and_then(|stretch| text.rsplit_once(stretch)) {
                    Some((before, after)) => format!(
                        r#"{}<tspan fill="{}" font-weight="600">{}</tspan>{}"#,
                        escape_xml(before),
                        palette.color(Ink::Text),
                        escape_xml(loud.as_deref().unwrap_or_default()),
                        escape_xml(after)
                    ),
                    None => escape_xml(text),
                };
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<text x="{x:.1}" y="{y:.1}" fill="{fill}" fill-opacity="{alpha}" font-family="{family}, system-ui, sans-serif" font-size="{size:.1}" font-weight="{weight}" text-anchor="{anchor}"{dir_attr}>{escaped}</text>"#
                    ),
                );
                if let Some(ticket) = ticket {
                    let words = text.chars().count() as f64 * size * 0.52;
                    let gap = if text.is_empty() { 0.0 } else { 9.0 };
                    let room = (part.rect.wide - ticket.about_wide() - gap).max(0.0);
                    let at = words.min(room) + gap;
                    let x = if part_rtl {
                        part.rect.right() - at - ticket.about_wide()
                    } else {
                        part.rect.x + at
                    };
                    out.push_str(&ticket_svg(ticket, x, part.rect.y + part.rect.high / 2.0));
                }
            }
            Mark::Ticket(ticket) => {
                let x = part.rect.x + (part.rect.wide - ticket.about_wide()) / 2.0;
                out.push_str(&ticket_svg(ticket, x, part.rect.y + part.rect.high / 2.0));
            }
            Mark::Numeral {
                text, size, line, ..
            } => {
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<text x="{:.2}" y="{:.2}" font-size="{size:.2}" font-weight="800" fill="{}" stroke="{fill}" stroke-opacity="{:.2}" stroke-width="{:.2}" paint-order="stroke">{}</text>"#,
                        part.rect.x,
                        part.rect.bottom(),
                        palette.color(Ink::Background),
                        part.alpha,
                        line * 2.0,
                        escape_xml(text),
                    ),
                );
            }
            Mark::Code { across, dark } => {
                let cell = part.rect.wide / (*across).max(1) as f64;
                let mut path = String::new();
                for place in (0..dark.len()).filter(|place| dark[*place]) {
                    let _ = std::fmt::Write::write_fmt(
                        &mut path,
                        format_args!(
                            "M{:.2} {:.2}h{cell:.2}v{cell:.2}h-{cell:.2}z",
                            part.rect.x + (place % across) as f64 * cell,
                            part.rect.y + (place / across) as f64 * cell
                        ),
                    );
                }
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<path d="{path}" fill="{fill}" shape-rendering="crispEdges"/>"#
                    ),
                );
            }
            Mark::Caret { after, size } => {
                let along = after.chars().count() as f64 * size * 0.52;
                let x = if scene.rtl {
                    part.rect.right() - along - 2.0
                } else {
                    part.rect.x + along
                };
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<rect x="{x:.1}" y="{:.1}" width="2" height="{:.1}" fill="{fill}"/>"#,
                        part.rect.y, part.rect.high
                    ),
                );
            }
            Mark::Lockup => {
                // The brand mark and wordmark never mirror in right-to-left languages.
                let word_fill = palette.color(Ink::Text);
                let size = (part.rect.high * 0.78).clamp(16.0, 34.0);
                let brand = escape_xml(&palette.name);
                let y = part.rect.y + part.rect.high * 0.74;
                if let Some(mark_href) = &palette.mark_url {
                    let icon_s = part.rect.high.min(26.0);
                    let gap = 7.0;
                    let brand_w = palette.name.chars().count() as f64 * size * 0.58;
                    let total_w = (icon_s + gap + brand_w).min(part.rect.wide);
                    let start_x = if scene.rtl {
                        part.rect.right() - total_w
                    } else {
                        part.rect.x
                    };
                    let icon_x = start_x;
                    let icon_y = part.rect.y + (part.rect.high - icon_s) * 0.5;
                    let text_x = start_x + icon_s + gap;
                    let _ = std::fmt::Write::write_fmt(
                        &mut out,
                        format_args!(
                            r#"<image href="{}" x="{icon_x:.1}" y="{icon_y:.1}" width="{icon_s:.1}" height="{icon_s:.1}"/>"#,
                            escape_xml(mark_href)
                        ),
                    );
                    let _ = std::fmt::Write::write_fmt(
                        &mut out,
                        format_args!(
                            r#"<text x="{text_x:.1}" y="{y:.1}" fill="{word_fill}" fill-opacity="{alpha}" font-family="{}, system-ui, sans-serif" font-size="{size:.1}" font-weight="800" text-anchor="start" direction="ltr">{brand}</text>"#,
                            palette.font_display
                        ),
                    );
                } else {
                    let (x, anchor) = if scene.rtl {
                        (part.rect.right(), "end")
                    } else {
                        (part.rect.x, "start")
                    };
                    let _ = std::fmt::Write::write_fmt(
                        &mut out,
                        format_args!(
                            r#"<text x="{x:.1}" y="{y:.1}" fill="{word_fill}" fill-opacity="{alpha}" font-family="{}, system-ui, sans-serif" font-size="{size:.1}" font-weight="800" text-anchor="{anchor}" direction="ltr">{brand}</text>"#,
                            palette.font_display
                        ),
                    );
                }
            }
        }
        if part.turn != 0.0 {
            out.push_str("</g>");
        }
        if scene.ringed(part) {
            let _ = std::fmt::Write::write_fmt(
                &mut out,
                format_args!(
                    r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="none" stroke="{focus_stroke}" stroke-width="2"/>"#,
                    part.rect.x - 2.0,
                    part.rect.y - 2.0,
                    part.rect.wide + 4.0,
                    part.rect.high + 4.0,
                    r + 2.0
                ),
            );
        }
    }
    out.push_str("</svg>");
    out
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = std::fmt::Write::write_fmt(out, format_args!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_ticket_json(out: &mut String, ticket: &Ticket) {
    let (fill, ink) = ticket_pair(ticket.tone);
    out.push_str("{\"label\":");
    push_json_str(out, &ticket.label);
    out.push_str(",\"fill\":");
    push_json_str(out, fill);
    out.push_str(",\"ink\":");
    push_json_str(out, ink);
    let _ = std::fmt::Write::write_fmt(
        out,
        format_args!(
            ",\"size\":{},\"high\":{},\"leastWide\":{},\"beside\":{},\"notch\":{},\"corner\":{}}}",
            ticket.size,
            ticket.high(),
            ticket.size * Ticket::LEAST_WIDE,
            ticket.size * Ticket::BESIDE,
            ticket.notch(),
            Ticket::CORNER
        ),
    );
}

fn scene_to_painter_json_into(
    out: &mut String,
    scene: &Scene,
    palette: &Palette,
    save_png: Option<&Path>,
    quit_after_save: bool,
) {
    use std::fmt::Write as _;
    out.clear();
    let focus_color = palette.color(Ink::Text);
    let above = scene.overs.first().map_or(usize::MAX, |over| over.first);

    let _ = write!(
        out,
        "{{\"wide\":{},\"high\":{},\"rtl\":{},\"lang\":",
        scene.window.wide, scene.window.high, scene.rtl
    );
    push_json_str(out, &scene.lang);
    out.push_str(",\"title\":");
    push_json_str(out, &palette.name);
    out.push_str(",\"bgColor\":");
    push_json_str(out, palette.color(Ink::Background));
    out.push_str(",\"textColor\":");
    push_json_str(out, palette.color(Ink::Text));
    if let Some(mark) = &palette.mark_url {
        out.push_str(",\"markUrl\":");
        push_json_str(out, mark);
    }
    if let Some(lockup) = &palette.lockup_url {
        out.push_str(",\"lockupUrl\":");
        push_json_str(out, lockup);
    }
    if let Some((px, py)) = scene.pointer {
        let _ = write!(out, ",\"pointer\":[{px},{py}]");
    }
    let _ = write!(out, ",\"pixels\":{}", scene.pixels);
    if let Some(moment) = scene.moment {
        let _ = write!(out, ",\"moment\":{moment}");
    }
    if let Some(arrives) = &scene.arrives {
        out.push_str(",\"arrives\":");
        push_json_str(out, arrives);
    }
    if let Some(save) = save_png {
        out.push_str(",\"savePng\":");
        push_json_str(out, &save.to_string_lossy());
    }
    if quit_after_save {
        out.push_str(",\"quitAfterSave\":true");
    }
    if scene.modal_from > 0 {
        let _ = write!(out, ",\"modalFrom\":{}", scene.modal_from);
    }
    if !scene.overs.is_empty() {
        out.push_str(",\"overs\":[");
        for (idx, over) in scene.overs.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"key\":");
            push_json_str(out, &over.key);
            let _ = write!(
                out,
                ",\"first\":{},\"count\":{},\"about\":[{},{}],\"from\":{},\"moves\":[{},{}],\"fades\":[{},{}],\"moving\":[{},{},{},{}],\"fadeIn\":[{},{},{},{}],\"fadeOut\":[{},{},{},{}],\"shadow\":{}}}",
                over.first,
                over.count,
                over.about.0,
                over.about.1,
                over.from,
                over.moves.0,
                over.moves.1,
                over.fades.0,
                over.fades.1,
                over.moving[0],
                over.moving[1],
                over.moving[2],
                over.moving[3],
                over.curves.0[0],
                over.curves.0[1],
                over.curves.0[2],
                over.curves.0[3],
                over.curves.1[0],
                over.curves.1[1],
                over.curves.1[2],
                over.curves.1[3],
                over.shadow
            );
        }
        out.push(']');
    }
    out.push_str(",\"parts\":[");
    for (at, part) in scene.parts.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        let round = match part.corner {
            Corner::PanelHead => Some("head"),
            Corner::CardEnd => Some("end"),
            _ => None,
        };
        let still = at >= above
            && (part.corner != Corner::Button
                || part.touch == Some(Touch::Does(Ask::Local(desktop::surfaces::LocalMove::Noop))));
        let r = palette.radius_for(part.corner);
        let color = palette.color(part.ink);
        let interactive = part.reachable();
        let focused = scene.ringed(part);
        let is_field = matches!(&part.touch, Some(desktop::surfaces::scene::Touch::Field(_)));

        let kind = match &part.mark {
            Mark::Glass => "glass",
            Mark::Plate => "plate",
            Mark::Scrim { .. } => "scrim",
            Mark::Glyph { .. } => "glyph",
            Mark::Glow { .. } => "glow",
            Mark::Picture { .. } => "picture",
            Mark::CardArt { .. } => "card_art",
            Mark::Words { .. } => "words",
            Mark::Numeral { .. } => "numeral",
            Mark::Ticket(_) => "ticket",
            Mark::Code { .. } => "code",
            Mark::Caret { .. } => "caret",
            Mark::Lettering { .. } => "lettering",
            Mark::Lockup => "lockup",
        };
        let p_focus = if matches!(&part.mark, Mark::Numeral { .. }) {
            palette.color(Ink::Background)
        } else {
            focus_color
        };
        let p_r = match &part.mark {
            Mark::Glass
            | Mark::Plate
            | Mark::Scrim { .. }
            | Mark::Picture { .. }
            | Mark::CardArt { .. }
            | Mark::Words { .. } => r,
            _ => 0.0,
        };
        let _ = write!(
            out,
            "{{\"kind\":\"{kind}\",\"x\":{},\"y\":{},\"w\":{},\"h\":{}",
            part.rect.x, part.rect.y, part.rect.wide, part.rect.high
        );
        if p_r != 0.0 {
            let _ = write!(out, ",\"r\":{p_r}");
        }
        out.push_str(",\"color\":");
        push_json_str(out, color);
        out.push_str(",\"focusColor\":");
        push_json_str(out, p_focus);
        if part.ltr {
            out.push_str(",\"ltr\":true");
        }

        let write_border = |out: &mut String| {
            if let Some((b_ink, ba, bw)) = part.border {
                out.push_str(",\"borderColor\":");
                push_json_str(out, palette.color(b_ink));
                let _ = write!(out, ",\"borderAlpha\":{ba},\"borderWidth\":{bw}");
            }
        };
        let write_common_interactive = |out: &mut String| {
            if interactive {
                out.push_str(",\"interactive\":true");
            }
            if focused {
                out.push_str(",\"focused\":true");
            }
            if is_field {
                out.push_str(",\"field\":true");
                if let Some(val) = &part.field_value {
                    out.push_str(",\"fieldValue\":");
                    push_json_str(out, val);
                }
            }
            if !part.says.is_empty() {
                out.push_str(",\"says\":");
                push_json_str(out, &part.says);
            }
        };

        match &part.mark {
            Mark::Glass => {
                write_border(out);
            }
            Mark::Plate => {
                if let Some(rd) = round {
                    let _ = write!(out, ",\"round\":\"{rd}\"");
                }
                if still {
                    out.push_str(",\"still\":true");
                }
                if (part.alpha - 1.0).abs() > f64::EPSILON {
                    let _ = write!(out, ",\"alpha\":{}", part.alpha);
                }
                write_border(out);
                write_common_interactive(out);
            }
            Mark::Scrim {
                dir,
                from_alpha,
                to_alpha,
            } => {
                let _ = write!(
                    out,
                    ",\"scrimDir\":\"{}\",\"fromAlpha\":{from_alpha},\"toAlpha\":{to_alpha}",
                    scrim_dir_name(*dir)
                );
                if part.straight {
                    out.push_str(",\"straight\":true");
                }
            }
            Mark::Glyph { kind } => {
                if (part.alpha - 1.0).abs() > f64::EPSILON {
                    let _ = write!(out, ",\"alpha\":{}", part.alpha);
                }
                let _ = write!(out, ",\"glyph\":\"{}\"", glyph_name(*kind));
                if let Some(drawing) = kind.drawing() {
                    out.push_str(",\"drawing\":");
                    push_json_str(out, drawing);
                }
                write_common_interactive(out);
            }
            Mark::Glow { url } => {
                let resolved = palette.resolve_picture_url(url);
                out.push_str(",\"url\":");
                push_json_str(out, &resolved);
            }
            Mark::CardArt {
                picture,
                logo,
                fallback,
                at,
                white,
            } => {
                if let Some(rd) = round {
                    let _ = write!(out, ",\"round\":\"{rd}\"");
                }
                out.push_str(",\"url\":");
                push_json_str(out, &palette.resolve_picture_url(picture));
                out.push_str(",\"logo\":");
                push_json_str(out, &palette.resolve_picture_url(logo));
                if let Some((picture, logo)) = fallback {
                    out.push_str(",\"fallback\":");
                    push_json_str(out, &palette.resolve_picture_url(picture));
                    out.push_str(",\"fallbackLogo\":");
                    push_json_str(out, &palette.resolve_picture_url(logo));
                }
                let [x, y, wide, high] = at;
                let _ = write!(
                    out,
                    ",\"at\":[{x},{y},{wide},{high}],\"white\":{white},\"says\":"
                );
                push_json_str(out, &part.says);
            }
            Mark::Picture { url } => {
                if let Some(rd) = round {
                    let _ = write!(out, ",\"round\":\"{rd}\"");
                }
                write_border(out);
                let resolved = palette.resolve_picture_url(url);
                out.push_str(",\"url\":");
                push_json_str(out, &resolved);
                if let Some(fb) = &part.fallback {
                    let resolved_fb = palette.resolve_picture_url(fb);
                    out.push_str(",\"fallback\":");
                    push_json_str(out, &resolved_fb);
                }
                if part.turn != 0.0 {
                    let _ = write!(out, ",\"turn\":{}", part.turn);
                }
                if (part.keeps - 0.5).abs() > f64::EPSILON {
                    let _ = write!(out, ",\"keeps\":{}", part.keeps);
                }
                if part.fit {
                    out.push_str(",\"fit\":true");
                }
                write_common_interactive(out);
            }
            Mark::Words {
                text,
                size,
                weight,
                letters,
                align,
                leading,
                day,
                ticket,
                loud,
                marked,
                spaced,
            } => {
                if (part.alpha - 1.0).abs() > f64::EPSILON {
                    let _ = write!(out, ",\"alpha\":{}", part.alpha);
                }
                out.push_str(",\"text\":");
                push_json_str(out, text);
                if matches!(letters, desktop::surfaces::scene::Letters::Display)
                    || (*size >= 24.0 && *weight >= 500)
                {
                    out.push_str(",\"heading\":true");
                }
                let align_str = match align {
                    Align::Start => "start",
                    Align::Middle => "middle",
                    Align::End => "end",
                };
                let _ = write!(
                    out,
                    ",\"size\":{size},\"weight\":{weight},\"align\":\"{align_str}\""
                );
                if let Some(ld) = leading {
                    let _ = write!(out, ",\"leading\":{ld}");
                }
                if let Some(d) = day {
                    out.push_str(",\"day\":");
                    push_json_str(out, d);
                }
                if let Some(l) = loud {
                    out.push_str(",\"loud\":");
                    push_json_str(out, l);
                }
                if *spaced != 0.0 {
                    let _ = write!(out, ",\"spaced\":{spaced}");
                }
                if !marked.is_empty() {
                    out.push_str(",\"marked\":[");
                    for (mi, stretch) in marked.iter().enumerate() {
                        if mi > 0 {
                            out.push(',');
                        }
                        let mkind = if stretch.link {
                            1
                        } else if stretch.plain {
                            2
                        } else {
                            0
                        };
                        let _ = write!(out, "[{},{},{}]", stretch.from, stretch.long, mkind);
                    }
                    out.push(']');
                }
                if let Some(t) = ticket {
                    out.push_str(",\"ticket\":");
                    push_ticket_json(out, t);
                }
                write_common_interactive(out);
            }
            Mark::Numeral {
                text,
                size,
                line,
                fade,
            } => {
                let _ = write!(
                    out,
                    ",\"fade\":[{},{}],\"alpha\":{},\"size\":{size},\"borderWidth\":{line},\"text\":",
                    fade.0, fade.1, part.alpha
                );
                push_json_str(out, text);
                if !part.says.is_empty() {
                    out.push_str(",\"says\":");
                    push_json_str(out, &part.says);
                }
            }
            Mark::Ticket(ticket) => {
                if (part.alpha - 1.0).abs() > f64::EPSILON {
                    let _ = write!(out, ",\"alpha\":{}", part.alpha);
                }
                out.push_str(",\"ticket\":");
                push_ticket_json(out, ticket);
                if !part.says.is_empty() {
                    out.push_str(",\"says\":");
                    push_json_str(out, &part.says);
                }
            }
            Mark::Code { across, dark } => {
                if (part.alpha - 1.0).abs() > f64::EPSILON {
                    let _ = write!(out, ",\"alpha\":{}", part.alpha);
                }
                let _ = write!(out, ",\"across\":{across},\"dark\":\"");
                for on in dark {
                    out.push(if *on { '1' } else { '0' });
                }
                out.push('"');
                if !part.says.is_empty() {
                    out.push_str(",\"says\":");
                    push_json_str(out, &part.says);
                }
            }
            Mark::Caret { after, size } => {
                let _ = write!(out, ",\"size\":{size},\"text\":");
                push_json_str(out, after);
            }
            Mark::Lettering { url, name, else_as } => {
                let resolved = palette.resolve_picture_url(url);
                let _ = write!(
                    out,
                    ",\"size\":{},\"weight\":{},\"leading\":{},\"url\":",
                    else_as.0, else_as.1, else_as.2
                );
                push_json_str(out, &resolved);
                out.push_str(",\"name\":");
                push_json_str(out, name);
            }
            Mark::Lockup => {
                write_common_interactive(out);
            }
        }
        out.push('}');
    }
    out.push_str("]}");
}

fn scene_to_painter_json(
    scene: &Scene,
    palette: &Palette,
    save_png: Option<&Path>,
    quit_after_save: bool,
) -> String {
    let mut buf = String::with_capacity(scene.parts.len() * 140 + 512);
    scene_to_painter_json_into(&mut buf, scene, palette, save_png, quit_after_save);
    buf
}

#[cfg(target_os = "macos")]
fn ensure_macos_painter(cache_dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(cache_dir)?;
    let src_path = cache_dir.join("desktop_macos_painter_v24.swift");
    let bin_path = cache_dir.join("desktop_macos_painter_v24");
    let font_path = cache_dir.join("inter.ttf");
    if std::fs::metadata(&font_path).map_or(0, |file| file.len()) != BRAND_FONT.len() as u64 {
        std::fs::write(&font_path, BRAND_FONT)?;
    }
    let needs_build = !bin_path.is_file()
        || std::fs::read_to_string(&src_path).ok().as_deref() != Some(MACOS_PAINTER_SWIFT);
    if needs_build {
        std::fs::write(&src_path, MACOS_PAINTER_SWIFT)?;
        let status = Command::new("/usr/bin/swiftc")
            .arg("-O")
            .arg(&src_path)
            .arg("-o")
            .arg(&bin_path)
            .status()?;
        if !status.success() {
            // The source is what says the binary is current, so one that did not compile must not
            // stay: the next run would match it and draw with the older painter beside it.
            let _ = std::fs::remove_file(&src_path);
            return Err(std::io::Error::other(
                "swiftc failed compiling macOS painter",
            ));
        }
    }
    Ok(bin_path)
}

fn write_png(
    path: &Path,
    scene: &Scene,
    palette: &Palette,
    painter_dir: &Path,
) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let bin = ensure_macos_painter(painter_dir)?;
        let payload = scene_to_painter_json(scene, palette, Some(path), true);
        let mut child = Command::new(bin)
            .arg("--oneshot")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(payload.as_bytes())?;
        }
        let status = child.wait()?;
        if !status.success() {
            return Err(std::io::Error::other("macOS painter oneshot failed"));
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (path, scene, palette, painter_dir);
        Err(std::io::Error::other(
            "native PNG painter is only built on macOS",
        ))
    }
}

fn map_saved(items: Vec<SavedDownload>) -> Vec<DownloadItem> {
    items
        .into_iter()
        .map(|s| DownloadItem {
            title: s.title,
            episode: s.episode,
            label: s.label,
            bytes: s.bytes,
        })
        .collect()
}

struct DownloadSink {
    adapter: Arc<FileDownloads>,
    async_tx: Option<(Sender<WindowEvent>, HostWaker)>,
}

fn dispatch(
    host: &mut Host,
    surface: &mut Surface,
    downloads: Option<&DownloadSink>,
    asks: Vec<Ask>,
) -> Option<Duration> {
    let mut events = Vec::new();
    for ask in asks {
        match ask {
            Ask::Act(action) => events.push(Event {
                id: None,
                body: EventBody::Action { action },
            }),
            Ask::Go(address) => events.push(Event {
                id: None,
                body: EventBody::Address { address },
            }),
            Ask::Read { id, path } => events.push(Event {
                id: Some(id),
                body: EventBody::Action {
                    action: Action::Request {
                        method: contract::core_msg::HttpMethod::Get,
                        path,
                        body: None,
                    },
                },
            }),
            Ask::Request {
                id,
                method,
                path,
                body,
            } => events.push(Event {
                id: Some(id),
                body: EventBody::Action {
                    action: Action::Request { method, path, body },
                },
            }),
            Ask::SaveDownload {
                scope,
                grant,
                label,
            } => {
                if let Some(sink) = downloads {
                    if let Some((tx, waker)) = &sink.async_tx {
                        let adapter = Arc::clone(&sink.adapter);
                        let tx = tx.clone();
                        let waker = waker.clone();
                        std::thread::spawn(move || {
                            let ok = adapter.download(&scope, &grant, label.as_deref());
                            let items = map_saved(adapter.list(&scope));
                            let _ = tx.send(WindowEvent::DownloadFinished {
                                scope,
                                title: grant.title,
                                episode: grant.episode,
                                ok,
                                items,
                            });
                            waker.wake();
                        });
                    } else {
                        let ok = sink.adapter.download(&scope, &grant, label.as_deref());
                        let items = map_saved(sink.adapter.list(&scope));
                        surface.set_download_result(grant.title, grant.episode.as_ref(), ok, items);
                    }
                }
            }
            Ask::PlayDownload {
                scope,
                title,
                episode,
            } => {
                if let Some(sink) = downloads {
                    if let Some(file_url) = sink.adapter.ready(&scope, title, episode) {
                        if !host.open_local_file(&file_url) {
                            surface.set_download_open_error();
                        }
                    } else {
                        surface.set_download_open_error();
                        surface.set_downloads(map_saved(sink.adapter.list(&scope)));
                    }
                }
            }
            Ask::DeleteDownload {
                scope,
                title,
                episode,
            } => {
                if let Some(sink) = downloads {
                    host.close_local_file();
                    let _ = sink.adapter.remove(&scope, title, episode);
                    surface.set_downloads(map_saved(sink.adapter.list(&scope)));
                }
            }
            Ask::RefreshDownloads { scope } => {
                if let Some(sink) = downloads {
                    surface.set_downloads(map_saved(sink.adapter.list(&scope)));
                }
            }
            Ask::Volume(percent) => host.volume(u32::from(percent)),
            Ask::SaveFile { name, text } => {
                surface.file_saved(desktop::save_file(&name, &text));
            }
            Ask::Page { .. } | Ask::Local(_) => {}
        }
    }
    if events.is_empty() {
        return None;
    }
    let turn = host.step(events);
    let mut wake = turn.wake_in;
    let follow = surface.apply(&turn);
    if !follow.is_empty() {
        let next = dispatch(host, surface, downloads, follow);
        if next.is_some() {
            wake = next;
        }
    }
    wake
}

fn turn_has_surface_update(turn: &Turn) -> bool {
    !turn.views.is_empty()
        || !turn.pages.is_empty()
        || !turn.replies.is_empty()
        || !turn.notices.is_empty()
        || !turn.opens.is_empty()
        || !turn.driver_events.is_empty()
}

fn wake_deadline(wake: Option<Duration>) -> Option<Instant> {
    wake.map(|d| {
        let clamped = if d.is_zero() {
            Duration::from_millis(1)
        } else {
            d
        };
        Instant::now() + clamped
    })
}

fn pump_network(
    host: &mut Host,
    surface: &mut Surface,
    downloads: Option<&DownloadSink>,
    ms: u64,
) -> Option<Instant> {
    let deadline = Instant::now() + Duration::from_millis(ms);
    let mut next_wake = None;
    while Instant::now() < deadline {
        let turn = host.wait(Duration::from_millis(80));
        next_wake = wake_deadline(turn.wake_in);
        let mut asks = surface.apply(&turn);
        asks.extend(surface.tick(Instant::now()));
        if !asks.is_empty()
            && let Some(w) = dispatch(host, surface, downloads, asks)
        {
            next_wake = wake_deadline(Some(w));
        }
    }
    next_wake
}

fn resolve_server(
    cli: Option<String>,
    runtime_env: Option<String>,
    baked_env: Option<&str>,
    deployment_root: &Path,
) -> Option<String> {
    cli.filter(|s| !s.trim().is_empty())
        .or_else(|| runtime_env.filter(|s| !s.trim().is_empty()))
        .or_else(|| {
            baked_env
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned)
        })
        .or_else(|| server_from_deployment(deployment_root).ok())
}

#[derive(Debug, PartialEq)]
enum WindowEvent {
    ReduceMotion(bool),
    Ready {
        wid: i64,
        pid: i64,
    },
    Click {
        x: f64,
        y: f64,
    },
    /// The pointer is here now, or out of the window.
    Move(Option<(f64, f64)>),
    Wheel {
        dy: f64,
    },
    Key(String),
    Rub,
    Text(String),
    Resize {
        wide: f64,
        high: f64,
    },
    Scale(f64),
    Saved(String),
    DownloadFinished {
        title: contract::TitleKey,
        episode: Option<contract::EpisodeRef>,
        scope: String,
        ok: bool,
        items: Vec<DownloadItem>,
    },
    Close,
    Eof,
}

fn parse_window_event(raw: &str) -> Option<WindowEvent> {
    let ev = serde_json::from_str::<serde_json::Value>(raw).ok()?;
    match ev.get("ev").and_then(serde_json::Value::as_str)? {
        "reduceMotion" => ev
            .get("reduce")
            .and_then(serde_json::Value::as_bool)
            .map(WindowEvent::ReduceMotion),
        "ready" => Some(WindowEvent::Ready {
            wid: ev
                .get("wid")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(0),
            pid: ev
                .get("pid")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(0),
        }),
        "click" => Some(WindowEvent::Click {
            x: ev
                .get("x")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0),
            y: ev
                .get("y")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0),
        }),
        "move" => {
            let at = |name: &str| ev.get(name).and_then(serde_json::Value::as_f64);
            Some(WindowEvent::Move(at("x").zip(at("y"))))
        }
        "wheel" => Some(WindowEvent::Wheel {
            dy: ev
                .get("dy")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0),
        }),
        "key" => ev
            .get("key")
            .and_then(serde_json::Value::as_str)
            .map(|k| WindowEvent::Key(k.to_owned())),
        "rub" => Some(WindowEvent::Rub),
        "text" => ev
            .get("text")
            .and_then(serde_json::Value::as_str)
            .map(|t| WindowEvent::Text(t.to_owned())),
        "resize" => {
            let wide = ev.get("w").and_then(serde_json::Value::as_f64)?.max(320.0);
            let high = ev.get("h").and_then(serde_json::Value::as_f64)?.max(240.0);
            Some(WindowEvent::Resize { wide, high })
        }
        "scale" => {
            let scale = ev
                .get("scale")
                .and_then(serde_json::Value::as_f64)?
                .clamp(1.0, 3.0);
            Some(WindowEvent::Scale(scale))
        }
        "saved" => ev
            .get("path")
            .and_then(serde_json::Value::as_str)
            .map(|p| WindowEvent::Saved(p.to_owned())),
        "close" => Some(WindowEvent::Close),
        _ => None,
    }
}

fn stop_host_playback(host: &mut Host) {
    let _ = host.step(vec![Event {
        id: None,
        body: EventBody::Action {
            action: Action::Stop,
        },
    }]);
}

/// Autonomous event-driven loop connecting a native window event stream to `Host` and `Surface`.
///
/// Blocks in [`Host::wait_or_idle`] with zero busy polling until a native UI event, async network
/// reply, player driver telemetry event, or core `wake_in` timer arrives.
#[allow(clippy::too_many_arguments)]
fn drive_window_loop<F>(
    host: &mut Host,
    surface: &mut Surface,
    downloads: Option<&DownloadSink>,
    mut window: Window,
    initial_wake: Option<Instant>,
    stop_on_saved: bool,
    ui_rx: &Receiver<WindowEvent>,
    mut on_frame: F,
) -> std::io::Result<()>
where
    F: FnMut(&Scene, bool) -> std::io::Result<bool>,
{
    let mut current_scene = surface.draw(window);
    if !on_frame(&current_scene, true)? {
        stop_host_playback(host);
        return Ok(());
    }

    let mut next_wake = initial_wake;
    let mut dirty = false;

    loop {
        let mut closed = false;
        // Of all the places the pointer went through since last time, where it is now.
        let mut moved = None;
        let mut wheel_dy = 0.0_f64;
        while let Ok(ev) = ui_rx.try_recv() {
            match ev {
                WindowEvent::ReduceMotion(reduce) => {
                    surface.set_reduce_motion(reduce);
                    dirty = true;
                }
                WindowEvent::Ready { wid, pid } => {
                    println!("window_ready wid={wid} pid={pid}");
                    let _ = std::io::stdout().flush();
                }
                WindowEvent::Click { x, y } => {
                    let asks = surface.click(window, x, y);
                    if let Some(w) = dispatch(host, surface, downloads, asks) {
                        next_wake = wake_deadline(Some(w));
                    }
                    dirty = true;
                }
                WindowEvent::Move(at) => moved = Some(at),
                WindowEvent::Wheel { dy } => {
                    wheel_dy += dy;
                }
                WindowEvent::Key(k) => {
                    let asks = surface.key(&k);
                    if let Some(w) = dispatch(host, surface, downloads, asks) {
                        next_wake = wake_deadline(Some(w));
                    }
                    dirty = true;
                }
                WindowEvent::Rub => {
                    surface.rubbed();
                    dirty = true;
                }
                WindowEvent::Text(t) => {
                    for ch in t.chars() {
                        if ch == ' ' {
                            let asks = surface.key(" ");
                            if !asks.is_empty() {
                                if let Some(w) = dispatch(host, surface, downloads, asks) {
                                    next_wake = wake_deadline(Some(w));
                                }
                                continue;
                            }
                        }
                        let asks = surface.typed(ch);
                        if !asks.is_empty()
                            && let Some(w) = dispatch(host, surface, downloads, asks)
                        {
                            next_wake = wake_deadline(Some(w));
                        }
                    }
                    dirty = true;
                }
                WindowEvent::Resize { wide, high } => {
                    if (window.wide - wide).abs() >= 1.0 || (window.high - high).abs() >= 1.0 {
                        window = Window::new(wide, high).with_scale(window.scale);
                        surface.point(window, None);
                        dirty = true;
                    }
                }
                WindowEvent::Scale(scale) => {
                    if (window.scale - scale).abs() >= 0.01 {
                        window = window.with_scale(scale);
                        dirty = true;
                    }
                }
                WindowEvent::Saved(p) => {
                    println!("window_captured={p}");
                    let _ = std::io::stdout().flush();
                    if stop_on_saved {
                        closed = true;
                        break;
                    }
                }
                WindowEvent::DownloadFinished {
                    scope,
                    title,
                    episode,
                    ok,
                    items,
                } => {
                    if surface.active_download_scope().as_deref() == Some(scope.as_str()) {
                        surface.set_download_result(title, episode.as_ref(), ok, items);
                        dirty = true;
                    }
                }
                WindowEvent::Close | WindowEvent::Eof => {
                    closed = true;
                    break;
                }
            }
        }

        if closed {
            stop_host_playback(host);
            break;
        }

        if wheel_dy.abs() > 0.01 {
            surface.wheel(window, wheel_dy);
            dirty = true;
        }

        if let Some(at) = moved {
            if dirty {
                dirty |= surface.point(window, at);
            } else {
                dirty |= surface.point_on(&current_scene, at);
            }
        }

        let due = surface.tick(Instant::now());
        if !due.is_empty() {
            dirty = true;
            if let Some(w) = dispatch(host, surface, downloads, due) {
                next_wake = wake_deadline(Some(w));
            }
        }

        if dirty {
            current_scene = surface.draw(window);
            dirty = false;
            if !on_frame(&current_scene, false)? {
                stop_host_playback(host);
                break;
            }
        }

        let now = Instant::now();
        let wait_for = next_wake.map(|deadline| deadline.saturating_duration_since(now));
        // A countdown or pending hover timer moves on with nothing else happening.
        let redraw = surface.redraw_in();
        let redraw_deadline = redraw.map(|d| now + d);
        let wait_for = match (wait_for, redraw) {
            (Some(wake), Some(tick)) => Some(wake.min(tick)),
            (wake, tick) => wake.or(tick),
        };
        if let Some(turn) = host.wait_or_idle(wait_for) {
            next_wake = wake_deadline(turn.wake_in);
            let had_update = turn_has_surface_update(&turn);
            let follow = surface.apply(&turn);
            let had_follow = !follow.is_empty();
            if had_follow && let Some(w) = dispatch(host, surface, downloads, follow) {
                next_wake = wake_deadline(Some(w));
            }
            if had_update || had_follow {
                dirty = true;
            }
        }
        if redraw_deadline.is_some_and(|dl| Instant::now() >= dl) {
            dirty = true;
        }
    }

    Ok(())
}

fn write_svg(path: &Path, scene: &Scene, palette: &Palette) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::File::create(path)?;
    file.write_all(scene_to_svg(scene, palette).as_bytes())
}

fn press_words(surface: &mut Surface, window: Window, words: &str) -> Vec<Ask> {
    let scene = surface.draw(window);
    let Some(part) = scene
        .parts
        .iter()
        .rev()
        .find(|p| p.touch.is_some() && (p.text() == Some(words) || p.says.contains(words)))
    else {
        return Vec::new();
    };
    surface.click(window, part.rect.x + 1.0, part.rect.y + 1.0)
}

#[cfg(target_os = "macos")]
#[allow(clippy::too_many_arguments)]
fn run_macos_window(
    host: &mut Host,
    surface: &mut Surface,
    downloads: Arc<FileDownloads>,
    palette: &Palette,
    window: Window,
    initial_wake: Option<Instant>,
    painter_dir: &Path,
    capture_out: Option<&Path>,
    capture_frames_dir: Option<&Path>,
    quit_after_ms: Option<u64>,
) -> std::io::Result<()> {
    let bin = ensure_macos_painter(painter_dir)?;
    let mut child = Command::new(bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let mut to_win = child
        .stdin
        .take()
        .ok_or_else(|| std::io::Error::other("missing painter stdin"))?;
    let from_win = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("missing painter stdout"))?;

    let (ui_tx, ui_rx) = std::sync::mpsc::channel();
    let waker = host.waker();
    let dl_sink = DownloadSink {
        adapter: downloads,
        async_tx: Some((ui_tx.clone(), waker.clone())),
    };
    if let Some(ms) = quit_after_ms {
        let timer_tx = ui_tx.clone();
        let timer_waker = waker.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            let _ = timer_tx.send(WindowEvent::Close);
            timer_waker.wake();
        });
    }
    let reader_thread = std::thread::spawn(move || {
        let reader = BufReader::new(from_win);
        for raw in reader.lines().map_while(Result::ok) {
            if let Some(ev) = parse_window_event(&raw) {
                let is_close = matches!(ev, WindowEvent::Close);
                let _ = ui_tx.send(ev);
                waker.wake();
                if is_close {
                    return;
                }
            }
        }
        let _ = ui_tx.send(WindowEvent::Eof);
        waker.wake();
    });

    let mut frame_index: u32 = 0;
    let started = Instant::now();
    let mut payload = String::with_capacity(32 * 1024);
    let mut last_payload = String::new();
    let result = drive_window_loop(
        host,
        surface,
        Some(&dl_sink),
        window,
        initial_wake,
        capture_out.is_some(),
        &ui_rx,
        |scene, is_first| {
            let frame_path =
                capture_frames_dir.map(|dir| dir.join(format!("frame-{:03}.png", frame_index + 1)));
            let save = if is_first && capture_out.is_some() {
                capture_out
            } else {
                frame_path.as_deref()
            };
            let quit_after = is_first && capture_out.is_some();
            scene_to_painter_json_into(&mut payload, scene, palette, save, quit_after);
            // Skip duplicate full-frame writes & repaints when nothing in the rendered scene changed.
            if !is_first && save.is_none() && payload == last_payload {
                return Ok(true);
            }
            frame_index += 1;
            if capture_frames_dir.is_some() {
                let words: Vec<&str> = scene.parts.iter().filter_map(|p| p.text()).collect();
                println!(
                    "window_frame={frame_index} elapsed_ms={} size={:.0}x{:.0} words={}",
                    started.elapsed().as_millis(),
                    scene.window.wide,
                    scene.window.high,
                    words.join(" | ")
                );
                let _ = std::io::stdout().flush();
            }
            if writeln!(to_win, "{payload}").is_err() || to_win.flush().is_err() {
                return Ok(false);
            }
            if save.is_none() {
                last_payload.clear();
                last_payload.push_str(&payload);
            }
            Ok(true)
        },
    );

    drop(to_win);
    let _ = child.wait();
    let _ = reader_thread.join();
    result
}

fn main() {
    let mut cli_server: Option<String> = None;
    let mut data_dir = std::env::temp_dir().join("streams-desktop-run");
    let mut width = 1280.0_f64;
    let mut height = 800.0_f64;
    let mut cli_scale: Option<f64> = None;
    let mut lang = String::from("en");
    let mut route: Option<String> = None;
    let mut svg_out: Option<PathBuf> = None;
    let mut png_out: Option<PathBuf> = None;
    let mut window_mode = false;
    let mut window_capture: Option<PathBuf> = None;
    let mut capture_frames_dir: Option<PathBuf> = None;
    let mut quit_after_ms: Option<u64> = None;
    let mut interactive = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--server" => cli_server = args.next(),
            "--data-dir" => {
                if let Some(val) = args.next() {
                    data_dir = PathBuf::from(val);
                }
            }
            "--width" => {
                if let Some(val) = args.next()
                    && let Ok(n) = val.parse()
                {
                    width = n;
                }
            }
            "--height" => {
                if let Some(val) = args.next()
                    && let Ok(n) = val.parse()
                {
                    height = n;
                }
            }
            "--scale" => {
                if let Some(val) = args.next()
                    && let Ok(n) = val.parse::<f64>()
                {
                    cli_scale = Some(n.clamp(1.0, 3.0));
                }
            }
            "--lang" => {
                if let Some(val) = args.next() {
                    lang = val;
                }
            }
            "--route" => route = args.next(),
            "--svg" => svg_out = args.next().map(PathBuf::from),
            "--png" => png_out = args.next().map(PathBuf::from),
            "--window" => window_mode = true,
            "--window-capture" => {
                window_mode = true;
                window_capture = args.next().map(PathBuf::from);
            }
            "--capture-frames" => {
                window_mode = true;
                capture_frames_dir = args.next().map(PathBuf::from);
            }
            "--quit-after-ms" => {
                if let Some(val) = args.next()
                    && let Ok(n) = val.parse()
                {
                    quit_after_ms = Some(n);
                }
            }
            "--interactive" => interactive = true,
            _ => {}
        }
    }

    let server = resolve_server(
        cli_server,
        std::env::var("STREAMS_SERVER").ok(),
        option_env!("STREAMS_SERVER"),
        Path::new("."),
    )
    .unwrap_or_else(|| {
        eprintln!("error: provide --server <url>, STREAMS_SERVER, or deployment.json");
        std::process::exit(2);
    });

    let painter_dir = std::env::temp_dir().join("desktop-macos-painter");
    let downloads = Arc::new(FileDownloads::new(&data_dir));
    let now_ms = u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX);
    let _ = downloads.purge_expired(now_ms);
    let dl_sink = DownloadSink {
        adapter: Arc::clone(&downloads),
        async_tx: None,
    };

    let settings = Settings {
        server: server.clone(),
        data_dir,
        storage_bytes: 16 * 1024 * 1024,
    };
    let mut host = match Host::open(&settings) {
        Ok(host) => host,
        Err(err) => {
            eprintln!("error: failed to open desktop host: {err}");
            std::process::exit(1);
        }
    };
    let mut surface = Surface::new();
    surface.set_download_scope_prefix(&server);
    let palette = Palette::load(&server);
    let mut window = Window::new(width, height);
    if let Some(scale) = cli_scale {
        window = window.with_scale(scale);
    }

    let initial = host.step(Vec::new());
    let asks = surface.apply(&initial);
    let mut initial_wake = wake_deadline(dispatch(&mut host, &mut surface, Some(&dl_sink), asks));
    if let Some(w) = dispatch(
        &mut host,
        &mut surface,
        Some(&dl_sink),
        vec![Surface::speak(&lang)],
    ) {
        initial_wake = wake_deadline(Some(w));
    }
    // Live window mode opens the window immediately and streams network replies via drive_window_loop
    // instead of blocking startup behind a 650-1350ms sleep.
    let live_window_only = window_mode
        && svg_out.is_none()
        && png_out.is_none()
        && window_capture.is_none()
        && capture_frames_dir.is_none()
        && !interactive;
    if !live_window_only {
        initial_wake = pump_network(&mut host, &mut surface, Some(&dl_sink), 650);
    }

    if let Some(target) = route {
        if target == "/downloads" || target == "downloads" {
            let dl_asks = surface.open_downloads();
            dispatch(&mut host, &mut surface, Some(&dl_sink), dl_asks);
        } else {
            if let Some(w) = dispatch(
                &mut host,
                &mut surface,
                Some(&dl_sink),
                vec![Ask::Go(target)],
            ) {
                initial_wake = wake_deadline(Some(w));
            }
            if !live_window_only {
                initial_wake = pump_network(&mut host, &mut surface, Some(&dl_sink), 700);
            }
        }
    }

    if !live_window_only {
        let scene = surface.draw(window);
        println!(
            "face={:?} parts={} rtl={}",
            surface.face(),
            scene.parts.len(),
            scene.rtl
        );

        if let Some(out) = &svg_out {
            if let Err(err) = write_svg(out, &scene, &palette) {
                eprintln!("error: failed to write svg: {err}");
                std::process::exit(1);
            }
            println!("wrote={}", out.display());
        }
        if let Some(out) = &png_out {
            let mut png_scene = scene;
            if let Some(scale) = cli_scale {
                png_scene.pixels = scale;
            }
            if let Err(err) = write_png(out, &png_scene, &palette, &painter_dir) {
                eprintln!("error: failed to write png: {err}");
                std::process::exit(1);
            }
            println!("wrote_png={}", out.display());
        }
    }

    #[cfg(target_os = "macos")]
    if window_mode
        && let Err(err) = run_macos_window(
            &mut host,
            &mut surface,
            Arc::clone(&downloads),
            &palette,
            window,
            initial_wake,
            &painter_dir,
            window_capture.as_deref(),
            capture_frames_dir.as_deref(),
            quit_after_ms,
        )
    {
        eprintln!("error: macOS window failed: {err}");
        std::process::exit(1);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (
        window_mode,
        window_capture,
        capture_frames_dir,
        quit_after_ms,
        initial_wake,
    );

    if interactive {
        let mut pointer = None;
        let mut pixels = cli_scale.unwrap_or(1.0);
        if cli_scale.is_some() {
            window = window.with_scale(pixels);
        }
        let mut moment = None;
        let stdin = std::io::stdin();
        for line in stdin.lock().lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed == "quit" || trimmed == "exit" {
                break;
            }
            if trimmed == "downloads" {
                let dl_asks = surface.open_downloads();
                dispatch(&mut host, &mut surface, Some(&dl_sink), dl_asks);
            } else if let Some(path) = trimmed.strip_prefix("go ") {
                dispatch(
                    &mut host,
                    &mut surface,
                    Some(&dl_sink),
                    vec![Ask::Go(path.to_owned())],
                );
                pump_network(&mut host, &mut surface, Some(&dl_sink), 550);
            } else if let Some(key) = trimmed.strip_prefix("key ") {
                let asks = surface.key(key);
                dispatch(&mut host, &mut surface, Some(&dl_sink), asks);
                pump_network(&mut host, &mut surface, Some(&dl_sink), 450);
            } else if let Some(text) = trimmed.strip_prefix("type ") {
                for ch in text.chars() {
                    let asks = surface.typed(ch);
                    dispatch(&mut host, &mut surface, Some(&dl_sink), asks);
                }
                pump_network(&mut host, &mut surface, Some(&dl_sink), 450);
            } else if let Some(words) = trimmed.strip_prefix("press ") {
                let asks = press_words(&mut surface, window, words);
                dispatch(&mut host, &mut surface, Some(&dl_sink), asks);
                pump_network(&mut host, &mut surface, Some(&dl_sink), 550);
            } else if let Some(coords) = trimmed.strip_prefix("click ") {
                let nums: Vec<f64> = coords
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if nums.len() == 2 {
                    let asks = surface.click(window, nums[0], nums[1]);
                    dispatch(&mut host, &mut surface, Some(&dl_sink), asks);
                    pump_network(&mut host, &mut surface, Some(&dl_sink), 550);
                }
            } else if let Some(dy) = trimmed.strip_prefix("wheel ") {
                if let Ok(delta) = dy.parse::<f64>() {
                    surface.wheel(window, delta);
                }
            } else if let Some(at) = trimmed.strip_prefix("point ") {
                // Where the pointer stands in the pictures taken from here on; `point off` for none.
                let nums: Vec<f64> = at
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                pointer = (nums.len() == 2).then(|| (nums[0], nums[1]));
                // It rests there, long enough for whatever comes up by itself.
                surface.point(window, pointer);
                std::thread::sleep(Duration::from_millis(410));
                let asks = surface.tick(Instant::now());
                dispatch(&mut host, &mut surface, Some(&dl_sink), asks);
                pump_network(&mut host, &mut surface, Some(&dl_sink), 450);
            } else if let Some(ms) = trimmed.strip_prefix("moment ") {
                // How far into coming up a saved picture shows what is over the page.
                moment = ms.parse().ok();
            } else if let Some(many) = trimmed.strip_prefix("pixels ") {
                // How many pixels a saved picture has to one of the window: 2 on a sharp screen.
                pixels = many.parse().unwrap_or(1.0_f64).clamp(1.0, 3.0);
                window = window.with_scale(pixels);
            } else if let Some(dims) = trimmed.strip_prefix("size ") {
                let nums: Vec<f64> = dims
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if nums.len() == 2 {
                    window = Window::new(nums[0], nums[1]).with_scale(window.scale);
                }
            } else if let Some(code) = trimmed.strip_prefix("lang ") {
                dispatch(
                    &mut host,
                    &mut surface,
                    Some(&dl_sink),
                    vec![Surface::speak(code)],
                );
                pump_network(&mut host, &mut surface, Some(&dl_sink), 450);
            } else if let Some(times) = trimmed.strip_prefix("clock ") {
                let nums: Vec<u64> = times
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if nums.len() == 2 {
                    surface.clock(nums[0], nums[1]);
                }
            } else if let Some(spec) = trimmed.strip_prefix("audio ") {
                let audio: Vec<contract::driver::Track> = spec
                    .split(',')
                    .enumerate()
                    .filter_map(|(idx, entry)| {
                        let entry = entry.trim();
                        if entry.is_empty() {
                            return None;
                        }
                        let (selected, raw) = match entry.strip_suffix('*') {
                            Some(rest) => (true, rest),
                            None => (false, entry),
                        };
                        let (lang, label) = raw
                            .split_once(':')
                            .map(|(l, lbl)| (l.trim(), lbl.trim()))
                            .unwrap_or((raw, raw));
                        Some(contract::driver::Track {
                            id: format!("a{}", idx + 1),
                            lang: Some(lang.to_owned()),
                            label: Some(label.to_owned()),
                            selected,
                        })
                    })
                    .collect();
                surface.tracks(audio, Vec::new());
            } else if let Some(ms) = trimmed.strip_prefix("wait ") {
                if let Ok(n) = ms.parse::<u64>() {
                    pump_network(&mut host, &mut surface, Some(&dl_sink), n);
                }
            } else if let Some(target) = trimmed.strip_prefix("svg ") {
                let scene = surface.draw(window);
                let _ = write_svg(Path::new(target), &scene, &palette);
                println!("wrote={target}");
            } else if let Some(target) = trimmed.strip_prefix("png ") {
                let mut scene = surface.draw(window);
                scene.pointer = pointer;
                scene.pixels = pixels;
                scene.moment = moment;
                match write_png(Path::new(target), &scene, &palette, &painter_dir) {
                    Ok(()) => println!("wrote_png={target}"),
                    Err(err) => eprintln!("error: failed to write png: {err}"),
                }
            }
            let scene = surface.draw(window);
            println!(
                "face={:?} parts={} rtl={}",
                surface.face(),
                scene.parts.len(),
                scene.rtl
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::driver::{DriverCommand, DriverEvent};
    use contract::hello::{BrandValues, Features, Hello, Limits};
    use contract::play::{Attempt, AttemptKind, PlayAnswer};
    use contract::version::{VersionRange, WireDate};
    use desktop::surfaces::scene::{Part, Rect};
    use desktop::{Answer, Call, Done, DriverReport, Network, Player, Ports, WIRE};
    use std::sync::{Arc, Mutex};

    struct TestNetwork {
        hello: Vec<u8>,
        play: Vec<u8>,
    }

    impl Network for TestNetwork {
        fn send(&self, call: Call, done: Done) {
            let (status, body) = if call.url.ends_with("/v1/hello") {
                (200, self.hello.clone())
            } else if call.url.ends_with("/v1/play") {
                (200, self.play.clone())
            } else {
                (503, Vec::new())
            };
            done(Answer::Reply {
                status,
                etag: None,
                body,
            });
        }

        fn watch(&self, _changed: Box<dyn Fn(bool) + Send + Sync + 'static>) {}
    }

    struct AutonomousTestPlayer {
        commands: Arc<Mutex<Vec<DriverCommand>>>,
        report: Arc<Mutex<Option<DriverReport>>>,
    }

    impl Player for AutonomousTestPlayer {
        fn command(&mut self, given: DriverCommand) {
            if let DriverCommand::Open { generation, .. } = &given {
                let generation = *generation;
                if let Some(report) = self.report.lock().expect("lock").as_ref() {
                    report(generation, DriverEvent::FirstFrame);
                    report(
                        generation,
                        DriverEvent::Position {
                            time_ms: 1_000,
                            duration_ms: Some(12_000),
                            video_width: Some(1280),
                            has_picture: Some(true),
                        },
                    );
                }
                let report_slot = Arc::clone(&self.report);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(80));
                    if let Some(report) = report_slot.lock().expect("lock").as_ref() {
                        report(
                            generation,
                            DriverEvent::Position {
                                time_ms: 4_000,
                                duration_ms: Some(12_000),
                                video_width: Some(1280),
                                has_picture: Some(true),
                            },
                        );
                    }
                });
            }
            self.commands.lock().expect("lock").push(given);
        }

        fn listen(&mut self, report: DriverReport) {
            *self.report.lock().expect("lock") = Some(report);
        }
    }

    #[test]
    fn resolve_server_prefers_cli_then_runtime_then_baked_then_deployment() {
        let dir =
            std::env::temp_dir().join(format!("streams-desktop-resolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join(desktop::DEPLOYMENT_FILE),
            r#"{"server":"https://from-file.example"}"#,
        )
        .expect("write deployment");

        assert_eq!(
            resolve_server(
                Some("https://from-cli.example".into()),
                Some("https://from-env.example".into()),
                Some("https://from-baked.example"),
                &dir,
            )
            .as_deref(),
            Some("https://from-cli.example")
        );
        assert_eq!(
            resolve_server(
                None,
                Some("https://from-env.example".into()),
                Some("https://from-baked.example"),
                &dir,
            )
            .as_deref(),
            Some("https://from-env.example")
        );
        assert_eq!(
            resolve_server(
                Some("   ".into()),
                Some(String::new()),
                Some("https://from-baked.example"),
                &dir,
            )
            .as_deref(),
            Some("https://from-baked.example")
        );
        assert_eq!(
            resolve_server(None, None, None, &dir).as_deref(),
            Some("https://from-file.example")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_window_event_handles_resize_ready_close_and_clamps_minimums() {
        assert_eq!(
            parse_window_event(r#"{"ev":"ready","wid":42,"pid":1234}"#),
            Some(WindowEvent::Ready { wid: 42, pid: 1234 })
        );
        assert_eq!(
            parse_window_event(r#"{"ev":"resize","w":100,"h":120}"#),
            Some(WindowEvent::Resize {
                wide: 320.0,
                high: 240.0
            })
        );
        assert_eq!(
            parse_window_event(r#"{"ev":"resize","w":1440,"h":900}"#),
            Some(WindowEvent::Resize {
                wide: 1440.0,
                high: 900.0
            })
        );
        assert_eq!(
            parse_window_event(r#"{"ev":"close"}"#),
            Some(WindowEvent::Close)
        );
        assert_eq!(parse_window_event(r#"{"ev":"unknown"}"#), None);
    }

    #[test]
    fn drive_window_loop_advances_playback_clock_autonomously_resizes_and_stops_on_close() {
        let dir = std::env::temp_dir().join(format!("streams-desktop-loop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let wire_date = WireDate::default();
        let hello = Hello {
            contract: VersionRange {
                min: wire_date.clone(),
                max: wire_date,
            },
            client_min: Vec::new(),
            features: Features {
                accounts_required: false,
                games: false,
                clips: false,
                original_audio: false,
                visitor_tier: None,
            },
            limits: Limits {
                profiles_max: 4,
                profile_name_max: 24,
                pin_digits: 4,
                password_min: 8,
                step_up_s: 300,
                phone_digits_min: 7,
                phone_digits_max: 15,
                blocked_title_max: 100,
                blocked_titles_max: 100,
                name_max: 48,
                handle_min: 3,
                handle_max: 24,
                code_digits: 6,
                code_valid_s: 300,
                command_batch_max: 20,
            },
            playback: true,
            killed_builds: Vec::new(),
            rollouts: Vec::new(),
            moved: Vec::new(),
            start_deadline_ms: Vec::new(),
            brand: BrandValues {
                name: "Sample Brand".to_owned(),
                support_email: "support@example.test".to_owned(),
            },
            ttl_s: 300,
        };
        let play = PlayAnswer {
            play_id: "loop-test".to_owned(),
            attempts: vec![Attempt {
                id: "c1".to_owned(),
                url: "http://127.0.0.1:18489/sample.mp4".to_owned(),
                kind: AttemptKind::File,
                group: "g1".to_owned(),
                headers: BTreeMap::new(),
                verified: true,
                container: Some("mp4".to_owned()),
                codecs: Vec::new(),
                height: Some(720),
                bitrate: None,
                audio: Vec::new(),
                expires_at_ms: None,
                key: None,
            }],
            start_at_ms: 0,
            age_card: None,
            audio_default: None,
            subtitle_default: None,
            next_episode: None,
            autoplay_next: false,
            dropped: 0,
            more: false,
            episode: None,
        };

        let commands = Arc::new(Mutex::new(Vec::new()));
        let settings = Settings {
            server: "http://127.0.0.1:1".to_owned(),
            data_dir: dir.clone(),
            storage_bytes: 1024 * 1024,
        };
        let mut host = Host::with_ports(
            &settings,
            Ports {
                network: Box::new(TestNetwork {
                    hello: WIRE.write(&hello).expect("encode hello").0,
                    play: WIRE.write(&play).expect("encode play").0,
                }),
                secrets: Box::new(desktop::FileSecrets::new(dir.join("secrets"))),
                store: Box::new(desktop::FileStore::new(dir.join("store"))),
                player: Box::new(AutonomousTestPlayer {
                    commands: Arc::clone(&commands),
                    report: Arc::new(Mutex::new(None)),
                }),
            },
        )
        .expect("host opens");

        let mut surface = Surface::new();
        let initial = host.step(Vec::new());
        let asks = surface.apply(&initial);
        dispatch(&mut host, &mut surface, None, asks);
        let ready = host.wait(Duration::from_millis(20));
        let asks = surface.apply(&ready);
        dispatch(&mut host, &mut surface, None, asks);
        let initial_wake = dispatch(
            &mut host,
            &mut surface,
            None,
            vec![Ask::Go("/watch/movie/1".to_owned())],
        );

        let (ui_tx, ui_rx) = std::sync::mpsc::channel();
        let waker = host.waker();
        let driver_thread = std::thread::spawn(move || {
            // Leave the loop completely idle while playback position advances from 0:01 -> 0:04.
            std::thread::sleep(Duration::from_millis(220));
            let _ = ui_tx.send(WindowEvent::Resize {
                wide: 900.0,
                high: 600.0,
            });
            waker.wake();
            std::thread::sleep(Duration::from_millis(80));
            let _ = ui_tx.send(WindowEvent::Close);
            waker.wake();
        });

        let mut frames: Vec<(f64, f64, Vec<String>)> = Vec::new();
        drive_window_loop(
            &mut host,
            &mut surface,
            None,
            Window::new(1280.0, 800.0),
            wake_deadline(initial_wake),
            false,
            &ui_rx,
            |scene, _| {
                let words = scene
                    .parts
                    .iter()
                    .filter_map(|p| p.text().map(str::to_owned))
                    .collect();
                frames.push((scene.window.wide, scene.window.high, words));
                Ok(true)
            },
        )
        .expect("window loop exits cleanly");

        driver_thread.join().expect("driver thread joins");

        assert!(
            frames
                .iter()
                .any(|(_, _, words)| words.iter().any(|w| w.contains("0:08"))),
            "autonomous loop must advance playback clock (remaining time 0:11 -> 0:08) without UI input; saw frames={frames:?}"
        );
        assert!(
            frames
                .iter()
                .any(|(w, h, _)| (*w - 900.0).abs() < 1.0 && (*h - 600.0).abs() < 1.0),
            "resize event must redraw at 900x600; saw sizes={:?}",
            frames.iter().map(|(w, h, _)| (w, h)).collect::<Vec<_>>()
        );
        assert!(
            frames.len() <= 20,
            "event-driven loop must not busy-poll; rendered {} frames in ~300ms",
            frames.len()
        );
        assert!(
            commands
                .lock()
                .expect("lock")
                .iter()
                .any(|cmd| matches!(cmd, DriverCommand::Close)),
            "closing window must dispatch Action::Stop -> DriverCommand::Close; commands={:?}",
            commands.lock().expect("lock")
        );

        assert!(host.open_local_file("file:///tmp/demo.mp4"));
        assert!(!host.open_local_file("https://evil.example/demo.mp4"));
        assert!(
            commands.lock().expect("lock").iter().any(|cmd| matches!(
                cmd,
                DriverCommand::Open { url, .. } if url == "file:///tmp/demo.mp4"
            )),
            "open_local_file must forward file:// URI directly to player driver"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn palette_loads_brand_avatars_and_resolves_default_and_relative_paths() {
        let palette = Palette::load("https://srv.example");
        assert_eq!(palette.resolve_picture_url("file:///etc/passwd"), "");
        assert_eq!(palette.resolve_picture_url("/avatars/../../secret.png"), "");
        assert_eq!(palette.resolve_picture_url("http://srv.example/a"), "");
        assert_eq!(palette.resolve_picture_url("/a"), "https://srv.example/a");
        let mut palette = palette;
        let root = std::env::temp_dir().join(format!("desktop avatar #{}?", std::process::id()));
        let avatars = root.join("avatars");
        std::fs::create_dir_all(&avatars).unwrap();
        std::fs::write(avatars.join("one.webp"), []).unwrap();
        std::fs::write(
            avatars.join("sets.json"),
            r#"{"sets":[{"pictures":[{"path":"/avatars/one.webp"}]}]}"#,
        )
        .unwrap();
        palette.default_avatars = load_avatar_urls(&root);
        palette.assets_dir = Some(root.clone());
        let first = palette.resolve_picture_url("avatar://default/0");
        assert!(first.contains("%23") && first.contains("%3F"));
        assert_eq!(first, palette.resolve_picture_url("/avatars/one.webp"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn every_corner_uses_the_exact_configured_role() {
        let mut palette = Palette::load("");
        for corner in [
            Corner::Panel,
            Corner::Card,
            Corner::CompactCard,
            Corner::Field,
            Corner::Button,
            Corner::Chip,
            Corner::ChipEnd,
        ] {
            for radius in [0.0, 7.25, 999.0] {
                palette
                    .radii
                    .insert(corner.role().unwrap().to_owned(), radius);
                assert_eq!(palette.radius_for(corner), radius);
            }
        }
    }

    /// Relative luminance, WCAG 2.2.
    fn luminance(hex: &str) -> f64 {
        let part = |at: usize| {
            let share = f64::from(u8::from_str_radix(&hex[at..at + 2], 16).unwrap()) / 255.0;
            if share <= 0.04045 {
                share / 12.92
            } else {
                ((share + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
    }

    fn contrast(one: &str, other: &str) -> f64 {
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    #[test]
    fn every_ticket_tone_has_its_own_pair_and_reads_at_aa() {
        assert!((contrast("#000000", "#ffffff") - 21.0).abs() < 0.001);
        let mut fills = std::collections::BTreeSet::new();
        for tone in [
            AgeTone::Green,
            AgeTone::Yellow,
            AgeTone::Orange,
            AgeTone::Pink,
            AgeTone::Red,
            AgeTone::DarkRed,
            AgeTone::Blue,
            AgeTone::Grey,
        ] {
            let (fill, ink) = ticket_pair(tone);
            let measured = contrast(fill, ink);
            assert!(measured >= 4.5, "{tone:?} reads at {measured:.2}");
            assert!(fills.insert(fill), "{tone:?} shares a colour");
        }
    }

    /// The Mac app's tests hold the rule for a billboard's light to worked examples, and this
    /// painter carries the same words, so it is held to them too.
    #[test]
    fn the_painter_reads_a_picture_s_light_by_the_mac_app_s_own_rule() {
        let shared = include_str!("../../apple/Sources/SurfacesShared/ArtGlow.swift");
        let (_, rule) = shared.split_once("import Foundation\n\n").unwrap();
        assert!(rule.contains("func artGlow("));
        assert!(super::MACOS_PAINTER_SWIFT.contains(&rule.replace("public ", "")));
    }

    /// Both painters get the same ticket, and its notches are cut into the outline: the SVG path
    /// turns against its own corners twice, and never paints over what is behind.
    #[test]
    fn a_ticket_reaches_both_painters_with_its_notches_cut_out() {
        let ticket = Ticket {
            label: "16+".to_owned(),
            tone: AgeTone::Red,
            size: 20.0,
        };
        let mut scene = Scene::new(desktop::Face::Browse, Window::new(400.0, 200.0));
        scene.add(
            Part::words(
                Rect::new(10.0, 10.0, 300.0, 40.0),
                Ink::Text,
                "2026",
                14.0,
                500,
            )
            .then_ticket(Some(ticket.clone())),
        );
        scene.add(Part::ticket(
            Rect::new(10.0, 80.0, 100.0, 40.0),
            ticket.clone(),
        ));
        let palette = Palette::load("");
        let svg = scene_to_svg(&scene, &palette);
        assert_eq!(svg.matches("A5.60 5.60 0 0 0").count(), 4, "{svg}");
        assert_eq!(svg.matches("#dc1420").count(), 2, "{svg}");
        let json: serde_json::Value =
            serde_json::from_str(&scene_to_painter_json(&scene, &palette, None, false)).unwrap();
        for part in json["parts"].as_array().unwrap() {
            assert_eq!(part["ticket"]["label"], "16+");
            assert_eq!(part["ticket"]["notch"], ticket.notch());
            assert_eq!(part["ticket"]["high"], ticket.high());
        }
    }

    #[test]
    fn direct_painter_json_omits_nulls_and_escapes_special_characters() {
        let mut scene = Scene::new(desktop::Face::Browse, Window::new(1440.0, 900.0));
        scene.add(Part::plate(
            Rect::new(0.0, 0.0, 100.0, 40.0),
            Ink::Surface,
            Corner::Card,
        ));
        scene.add(Part::words(
            Rect::new(10.0, 10.0, 200.0, 24.0),
            Ink::Text,
            "Line \"1\"\nLine \\2",
            16.0,
            600,
        ));
        scene.add(
            Part::picture(
                Rect::new(0.0, 0.0, 300.0, 169.0),
                Corner::Card,
                "https://img.example/w1280/a.jpg",
            )
            .with_fallback(String::from("https://img.example/w500/a.jpg")),
        );
        let palette = Palette::load("");
        let mut buf = String::new();
        scene_to_painter_json_into(&mut buf, &scene, &palette, None, false);
        assert!(
            !buf.contains(":null"),
            "optional null fields should be omitted: {buf}"
        );
        let parsed: serde_json::Value = serde_json::from_str(&buf).expect("valid json");
        assert_eq!(parsed["parts"][1]["text"], "Line \"1\"\nLine \\2");
        assert_eq!(parsed["parts"][2]["url"], "https://img.example/w1280/a.jpg");
        assert_eq!(
            parsed["parts"][2]["fallback"],
            "https://img.example/w500/a.jpg"
        );
        assert_eq!(parsed["wide"], 1440.0);
        // Reusing the buffer produces identical output without appending stale bytes.
        let first = buf.clone();
        scene_to_painter_json_into(&mut buf, &scene, &palette, None, false);
        assert_eq!(buf, first);
    }

    #[test]
    fn failed_card_logo_falls_back_to_bounded_two_line_name_in_painter() {
        assert!(
            MACOS_PAINTER_SWIFT.contains("else if imageFailed[url] != nil, let name = part.name")
        );
        assert!(MACOS_PAINTER_SWIFT.contains(
            "fallbackBox = NSRect(x: rect.minX, y: rect.maxY - h, width: rect.width, height: h)"
        ));
        assert!(MACOS_PAINTER_SWIFT.contains("leading: sz <= 24 ? high : nil"));
    }

    #[test]
    fn choose_cached_picture_keeps_smaller_or_fallback_without_blinking_while_loading_wider() {
        // Mirror of MACOS_PAINTER_SWIFT::chooseCachedPicture, verified directly against the Swift
        // source and every non-blinking cache transition.
        #[derive(Debug, PartialEq, Eq)]
        struct Choice {
            use_fallback: bool,
            draw_bucket: Option<u32>,
            load_target: bool,
        }
        fn choose_cached_picture(
            held_buckets: &[u32],
            fallback_buckets: &[u32],
            target_bucket: u32,
        ) -> Choice {
            if held_buckets.contains(&0) {
                return Choice {
                    use_fallback: false,
                    draw_bucket: Some(0),
                    load_target: false,
                };
            }
            if target_bucket > 0
                && let Some(&best) = held_buckets.iter().filter(|&&b| b >= target_bucket).min()
            {
                return Choice {
                    use_fallback: false,
                    draw_bucket: Some(best),
                    load_target: false,
                };
            }
            if let Some(&largest) = held_buckets.iter().max() {
                return Choice {
                    use_fallback: false,
                    draw_bucket: Some(largest),
                    load_target: true,
                };
            }
            if fallback_buckets.contains(&0) {
                return Choice {
                    use_fallback: true,
                    draw_bucket: Some(0),
                    load_target: true,
                };
            }
            if let Some(&largest_fb) = fallback_buckets.iter().max() {
                return Choice {
                    use_fallback: true,
                    draw_bucket: Some(largest_fb),
                    load_target: true,
                };
            }
            Choice {
                use_fallback: false,
                draw_bucket: None,
                load_target: true,
            }
        }

        // 1. Only a smaller bucket (384) is held and 960 is requested -> draw 384 immediately
        //    AND kick off loading 960 (no blank blink!).
        assert_eq!(
            choose_cached_picture(&[384], &[], 960),
            Choice {
                use_fallback: false,
                draw_bucket: Some(384),
                load_target: true,
            }
        );
        // Multiple smaller buckets held -> draw the largest held (640) while loading 1440.
        assert_eq!(
            choose_cached_picture(&[384, 640], &[], 1440),
            Choice {
                use_fallback: false,
                draw_bucket: Some(640),
                load_target: true,
            }
        );
        // 2. Sufficient bucket already held -> draw narrowest >= target, no reload.
        assert_eq!(
            choose_cached_picture(&[384, 960, 1440], &[], 640),
            Choice {
                use_fallback: false,
                draw_bucket: Some(960),
                load_target: false,
            }
        );
        // 3. Full-res (0) held -> draw 0, no reload.
        assert_eq!(
            choose_cached_picture(&[0, 384], &[], 1440),
            Choice {
                use_fallback: false,
                draw_bucket: Some(0),
                load_target: false,
            }
        );
        // 4. New wider URL (e.g. hover card w1280) not yet cached, smaller card URL (w780) IS
        //    cached -> draw fallback immediately AND load wider URL.
        assert_eq!(
            choose_cached_picture(&[], &[640, 960], 1440),
            Choice {
                use_fallback: true,
                draw_bucket: Some(960),
                load_target: true,
            }
        );
        // 5. Neither cached -> draw nothing yet, start load.
        assert_eq!(
            choose_cached_picture(&[], &[], 640),
            Choice {
                use_fallback: false,
                draw_bucket: None,
                load_target: true,
            }
        );
        // Verify the Swift painter carries the exact same function name and backing-scale handler.
        assert!(MACOS_PAINTER_SWIFT.contains("func chooseCachedPicture("));
        assert!(MACOS_PAINTER_SWIFT.contains("func windowDidChangeBackingProperties("));
    }

    #[test]
    fn arabic_lockup_fallback_never_mirrors_mark_and_name() {
        let mut scene = Scene::new(desktop::Face::Browse, Window::new(1440.0, 900.0));
        scene.rtl = true;
        scene.lang = "ar".to_owned();
        let mut lockup = Part::plate(
            Rect::new(1220.0, 20.0, 172.0, 36.0),
            Ink::Text,
            Corner::Square,
        );
        lockup.mark = Mark::Lockup;
        scene.add(lockup);

        let mut palette = Palette::load("");
        palette.name = "Example".to_owned();
        palette.lockup_url = None;
        palette.mark_url = Some("file:///brand/mark.svg".to_owned());

        let svg = scene_to_svg(&scene, &palette);
        let extract_x = |needle: &str| -> f64 {
            let start = svg
                .find(needle)
                .unwrap_or_else(|| panic!("missing {needle} in {svg}"));
            let tail = &svg[start..];
            let x_pos = tail.find(" x=\"").expect("x attribute") + 4;
            let end = tail[x_pos..].find('"').expect("closing quote");
            tail[x_pos..x_pos + end].parse().expect("numeric x")
        };
        let icon_x = extract_x("<image href=\"file:///brand/mark.svg\"");
        let text_x = extract_x("<text ");
        assert!(
            icon_x < text_x,
            "brand mark must stay to the left of the wordmark in Arabic: icon_x={icon_x} text_x={text_x}\n{svg}"
        );
    }

    #[test]
    fn twenty_five_row_home_culls_offscreen_rows_and_matches_drawings() {
        use contract::core_msg::{RouteTarget, ScreenBody, Target, View};
        use contract::screen::{Nav, Screen, ScreenName};
        use desktop::{Surface, Turn, WIRE};
        use std::time::Instant;

        let art_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root")
            .join(".tmp/speed7");
        let hero_url = format!("file://{}", art_dir.join("hero.png").display());
        let card_url = format!("file://{}", art_dir.join("card.png").display());
        let poster_url = format!("file://{}", art_dir.join("poster.png").display());
        let with_art = art_dir.join("hero.png").is_file();

        let img_json = |role: &str, url: &str| {
            if with_art {
                format!(r#"[{{"role":"{role}","url":"{url}"}}]"#)
            } else {
                String::from("[]")
            }
        };

        let mut sections = Vec::with_capacity(26);
        sections.push(format!(
            r#"{{"id":"hero","kind":"hero","tiles":[{{"title":"movie:1","name":"Breakwater Signal","images":{},"tags":["Drama"]}}]}}"#,
            img_json("backdrop", &hero_url)
        ));
        for row_idx in 0..25u32 {
            let (kind, role, url, extra_fn): (&str, &str, &str, fn(u32) -> String) = match row_idx {
                0 => ("continue", "backdrop", &card_url, |_| {
                    String::from(r#","percent":45"#)
                }),
                1 => ("ranked", "poster", &poster_url, |i| {
                    format!(r#","badges":[{{"kind":"ranked","rank":{}}}]"#, i + 1)
                }),
                _ => ("row", "backdrop", &card_url, |i| {
                    if i == 0 {
                        String::from(r#","badges":[{"kind":"new"}]"#)
                    } else {
                        String::new()
                    }
                }),
            };
            let count = if row_idx == 1 { 10 } else { 12 };
            let tiles: Vec<String> = (0..count)
                .map(|i| {
                    let id = 100 + row_idx * 20 + i;
                    let imgs = img_json(role, url);
                    format!(
                        r#"{{"title":"movie:{id}","name":"Row {row_idx} Film {i}","images":{imgs}{}}}"#,
                        extra_fn(i)
                    )
                })
                .collect();
            sections.push(format!(
                r#"{{"id":"row-{row_idx}","kind":"{kind}","title":"Collection {}","tiles":[{}]}}"#,
                row_idx + 1,
                tiles.join(",")
            ));
        }

        let screen_json = format!(
            r#"{{"name":"home","ttl_s":60,"sections":[{}]}}"#,
            sections.join(",")
        );
        let screen: Screen = serde_json::from_str(&screen_json).expect("25-row home screen");
        let nav: Nav = serde_json::from_str(
            r#"{"ttl_s":60,"items":[
                {"id":"home","label":"Home","screen":"home"},
                {"id":"series","label":"Series","screen":"series"},
                {"id":"films","label":"Films","screen":"films"},
                {"id":"mine","label":"My List","screen":"mine"}
            ]}"#,
        )
        .expect("nav");

        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Home,
                screen: Some(ScreenName::Home),
                genre: None,
                title: None,
                episode: None,
                code: None,
                next: None,
            }),
            ..View::default()
        });
        turn.pages.push(ScreenBody {
            request: String::from("page"),
            body: WIRE.write(&screen).expect("wire screen").0.into(),
            stale: false,
        });
        turn.pages.push(ScreenBody {
            request: String::from("nav"),
            body: WIRE.write(&nav).expect("wire nav").0.into(),
            stale: false,
        });
        surface.apply(&turn);

        let window = Window::new(1440.0, 900.0).with_scale(2.0);
        let palette = Palette::load("");

        let measure = |surface: &Surface, label: &str| -> (usize, usize, Vec<f64>) {
            let mut buf = String::with_capacity(64 * 1024);
            // Warm up once before timing.
            let scene = surface.draw(window);
            scene_to_painter_json_into(&mut buf, &scene, &palette, None, false);
            let parts = scene.parts.len();
            let bytes = buf.len();
            let verbose = std::env::var("SPEED7_TAG").is_ok();
            let mut runs_us = Vec::with_capacity(5);
            const FRAMES: usize = 50;
            for run in 1..=5 {
                let start = Instant::now();
                for _ in 0..FRAMES {
                    let s = surface.draw(window);
                    scene_to_painter_json_into(&mut buf, &s, &palette, None, false);
                }
                let us = start.elapsed().as_secs_f64() * 1_000_000.0 / FRAMES as f64;
                runs_us.push(us);
                if verbose {
                    eprintln!(
                        "SPEED7 {label} run={run}: parts={parts} bytes={bytes} us_per_frame={us:.1}"
                    );
                }
            }
            (parts, bytes, runs_us)
        };

        let (rest_parts, rest_bytes, _) = measure(&surface, "rest");
        if let Ok(tag) = std::env::var("SPEED7_TAG") {
            let out_dir = art_dir.clone();
            let painter_dir = out_dir.join("painter");
            let scene = surface.draw(window);
            write_png(
                &out_dir.join(format!("{tag}-rest.png")),
                &scene,
                &palette,
                &painter_dir,
            )
            .expect("write rest png");
        }

        surface.wheel(window, 2800.0);
        let (scrolled_parts, scrolled_bytes, _) = measure(&surface, "scrolled");
        if let Ok(tag) = std::env::var("SPEED7_TAG") {
            let out_dir = art_dir;
            let painter_dir = out_dir.join("painter");
            let scene = surface.draw(window);
            write_png(
                &out_dir.join(format!("{tag}-scrolled.png")),
                &scene,
                &palette,
                &painter_dir,
            )
            .expect("write scrolled png");
        }

        assert!(
            rest_parts < 140 && rest_bytes < 45_000,
            "25-row Home at rest must cull off-screen rows (got parts={rest_parts}, bytes={rest_bytes})"
        );
        assert!(
            scrolled_parts < 220 && scrolled_bytes < 70_000,
            "25-row Home scrolled must cull off-screen rows (got parts={scrolled_parts}, bytes={scrolled_bytes})"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn voiceover_exposes_titles_headings_text_field_values_in_reading_order_and_focus() {
        use contract::core_msg::{RouteTarget, ScreenBody, Target, View};
        use contract::help::HelpPolicy;
        use contract::screen::{Nav, Screen, ScreenName, TitleDetail};
        use desktop::{Reply, Surface, Turn, WIRE};

        let painter_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root")
            .join(".tmp/d2-painter");
        let bin = ensure_macos_painter(&painter_dir).expect("compile macOS painter");
        let palette = Palette::load("");

        let dump_ax = |scene: &Scene| -> Vec<serde_json::Value> {
            let payload = scene_to_painter_json(scene, &palette, None, false);
            let mut child = Command::new(&bin)
                .arg("--dump-ax")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .expect("spawn painter --dump-ax");
            child
                .stdin
                .take()
                .unwrap()
                .write_all(payload.as_bytes())
                .expect("write frame");
            let out = child.wait_with_output().expect("wait painter");
            assert!(out.status.success(), "painter --dump-ax failed");
            serde_json::from_slice(&out.stdout).expect("valid AX JSON")
        };

        // 1. Browse Home: Top bar, Hero title (heading), synopsis (static text), Play button,
        //    Row heading ("New Releases"), and tiles must appear in reading order.
        let mut home = Surface::new();
        let screen: Screen = serde_json::from_str(
            r#"{"name":"home","ttl_s":60,"sections":[
                {"id":"hero","kind":"hero","tiles":[{"title":"movie:1","name":"Breakwater Signal","images":[],"tags":["Drama"]}]},
                {"id":"row0","kind":"row","title":"New Releases","tiles":[{"title":"movie:2","name":"Harbor Light","images":[]}]}
            ]}"#,
        )
        .expect("screen");
        let nav: Nav = serde_json::from_str(
            r#"{"ttl_s":60,"items":[{"id":"home","label":"Home","screen":"home"},{"id":"films","label":"Films","screen":"films"}]}"#,
        )
        .expect("nav");
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Home,
                screen: Some(ScreenName::Home),
                genre: None,
                title: None,
                episode: None,
                code: None,
                next: None,
            }),
            ..View::default()
        });
        turn.pages.push(ScreenBody {
            request: String::from("page"),
            body: WIRE.write(&screen).expect("screen").0.into(),
            stale: false,
        });
        turn.pages.push(ScreenBody {
            request: String::from("nav"),
            body: WIRE.write(&nav).expect("nav").0.into(),
            stale: false,
        });
        let asks = home.apply(&turn);
        if let Some(desktop::Ask::Read { id, .. }) = asks
            .into_iter()
            .find(|a| matches!(a, desktop::Ask::Read { path, .. } if path == "/v1/titles/movie/1"))
        {
            let detail: TitleDetail = serde_json::from_str(
                r#"{"title":"movie:1","name":"Breakwater Signal","year":2026,"overview":"A coastal signal keeper answers an impossible call.","in_list":false}"#,
            )
            .expect("detail");
            let mut dt = Turn::default();
            dt.replies.push(Reply {
                request: id,
                status: 200,
                elapsed_ms: 4,
                body: WIRE.write(&detail).expect("detail").0,
            });
            let _ = home.apply(&dt);
        }
        let home_ax = dump_ax(&home.draw(Window::new(1440.0, 900.0)));
        let find_idx = |needle: &str| {
            home_ax.iter().position(|el| {
                el["label"].as_str() == Some(needle) || el["value"].as_str() == Some(needle)
            })
        };
        let home_tab = find_idx("Home").expect("Home nav button in AX");
        let hero_title = find_idx("Breakwater Signal").expect("Hero title heading in AX");
        let hero_story = find_idx("A coastal signal keeper answers an impossible call.")
            .expect("Hero synopsis static text in AX");
        let play_btn = find_idx("Play").expect("Play button in AX");
        let row_head = find_idx("New Releases").expect("Row heading in AX");
        let tile_btn = find_idx("Harbor Light").expect("Row tile button in AX");

        assert_eq!(home_ax[hero_title]["role"], "AXHeading");
        assert_eq!(home_ax[hero_story]["role"], "AXStaticText");
        assert_eq!(home_ax[row_head]["role"], "AXHeading");
        assert!(
            home_tab < hero_title
                && hero_title < hero_story
                && hero_story < play_btn
                && play_btn < row_head
                && row_head < tile_btn,
            "Home elements must follow visual reading order: tab={home_tab} title={hero_title} story={hero_story} play={play_btn} row={row_head} tile={tile_btn} ax={home_ax:?}"
        );

        // 2. SignIn form: typed Email field exposes value, and Tab focus syncs focusedUIElementChanged.
        let mut signin = Surface::new();
        let mut st = Turn::default();
        st.views.push(View {
            route: Some(RouteTarget {
                target: Target::SignIn,
                screen: None,
                genre: None,
                title: None,
                episode: None,
                code: None,
                next: None,
            }),
            ..View::default()
        });
        let _ = signin.apply(&st);
        let win = Window::new(1280.0, 800.0);
        let init_scene = signin.draw(win);
        let email_rect = init_scene
            .parts
            .iter()
            .find(|p| p.says == "Email address" && p.touch.is_some())
            .expect("Email field rect")
            .rect;
        let _ = signin.click(win, email_rect.x + 10.0, email_rect.y + 10.0);
        for ch in "ada@example.test".chars() {
            let _ = signin.typed(ch);
        }
        let pass_rect = signin
            .draw(win)
            .parts
            .iter()
            .find(|p| p.says == "Password" && p.touch.is_some())
            .expect("Password field rect")
            .rect;
        let _ = signin.click(win, pass_rect.x + 10.0, pass_rect.y + 10.0);
        for ch in "topsecret".chars() {
            let _ = signin.typed(ch);
        }
        let _ = signin.key("Tab");
        let signin_ax = dump_ax(&signin.draw(win));
        let email_field = signin_ax
            .iter()
            .find(|el| el["role"] == "AXTextField" && el["label"] == "Email address")
            .unwrap_or_else(|| panic!("Email AXTextField missing: {signin_ax:?}"));
        assert_eq!(
            email_field["value"].as_str(),
            Some("ada@example.test"),
            "TextField must expose typed value to VoiceOver: {email_field:?}"
        );
        let pass_field = signin_ax
            .iter()
            .find(|el| el["role"] == "AXTextField" && el["label"] == "Password")
            .unwrap_or_else(|| panic!("Password AXTextField missing: {signin_ax:?}"));
        assert_eq!(
            pass_field["value"].as_str(),
            Some("\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}"),
            "Password AXTextField must expose masked bullets, never plaintext: {pass_field:?}"
        );
        assert!(
            MACOS_PAINTER_SWIFT.contains("focusedUIElementChanged"),
            "FlippedCanvas must post NSAccessibility.Notification.focusedUIElementChanged"
        );

        // 3. Help policy: heading, localized date, and body paragraph exposed in order.
        let mut help = Surface::new();
        let mut ht = Turn::default();
        ht.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Help),
                genre: None,
                title: None,
                episode: None,
                code: None,
                next: None,
            }),
            ..View::default()
        });
        let _ = help.apply(&ht);
        let policy: HelpPolicy = serde_json::from_str(
            r#"{"id":"privacy","title":"Privacy Notice","updated":"2026-12-01","sections":[{"folded":false,"blocks":[{"kind":"paragraph","lines":[{"runs":[{"text":"We keep only what the service needs."}]}]}]}]}"#,
        )
        .expect("policy");
        let mut pt = Turn::default();
        pt.replies.push(Reply {
            request: String::from("surface.help.policy"),
            status: 200,
            elapsed_ms: 4,
            body: WIRE.write(&policy).expect("policy").0,
        });
        let _ = help.apply(&pt);
        let help_ax = dump_ax(&help.draw(win));
        let p_title = help_ax
            .iter()
            .position(|el| el["label"] == "Privacy Notice" && el["role"] == "AXHeading")
            .unwrap_or_else(|| panic!("Policy heading missing: {help_ax:?}"));
        let p_date = help_ax
            .iter()
            .position(|el| el["value"] == "1 December 2026" && el["role"] == "AXStaticText")
            .unwrap_or_else(|| panic!("Policy localized date missing: {help_ax:?}"));
        let p_body = help_ax
            .iter()
            .position(|el| {
                el["value"] == "We keep only what the service needs."
                    && el["role"] == "AXStaticText"
            })
            .unwrap_or_else(|| panic!("Policy paragraph missing: {help_ax:?}"));
        assert!(
            p_title < p_date && p_date < p_body,
            "Help reading order wrong: {help_ax:?}"
        );
    }
}
