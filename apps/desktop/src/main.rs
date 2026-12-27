//! Runnable native desktop host binary over `libdesktop`.
//!
//! Steps the real native `Host` + `Surface`, resolves brand roles from `brand.json`, supports an
//! interactive stdin loop (`go`, `key`, `type`, `press`, `click`, `wheel`, `lang`, `clock`, `svg`,
//! `png`, `quit`), writes self-contained SVG renderings, and on macOS paints native `AppKit` +
//! `CoreText` + `NSImage` windows and exact-pixel PNG renders without any `unsafe` Rust or extra
//! Cargo crate dependencies.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use contract::core_msg::{Action, Event, EventBody};
use desktop::surfaces::scene::{Align, Corner, Ink, Mark, Scene};
use desktop::{Ask, Host, Settings, Surface, Turn, Window, server_from_deployment};

const BRAND_JSON: &str = include_str!("../../../brand.json");

#[cfg(target_os = "macos")]
const MACOS_PAINTER_SWIFT: &str = r##"
import AppKit
import Foundation

struct PartDTO: Decodable {
    let kind: String
    let x: Double
    let y: Double
    let w: Double
    let h: Double
    let r: Double
    let color: String
    let text: String?
    let url: String?
    let says: String?
    let size: Double?
    let weight: Int?
    let align: String?
    let interactive: Bool
    let focused: Bool
    let focusColor: String
}

struct FrameDTO: Decodable {
    let wide: Double
    let high: Double
    let rtl: Bool
    let title: String
    let parts: [PartDTO]
    let savePng: String?
    let quitAfterSave: Bool?
}

func nsColor(_ hex: String) -> NSColor {
    var s = hex.trimmingCharacters(in: .whitespacesAndNewlines)
    if s.hasPrefix("#") { s.removeFirst() }
    guard s.count == 6, let val = UInt32(s, radix: 16) else { return .black }
    let r = CGFloat((val >> 16) & 0xFF) / 255.0
    let g = CGFloat((val >> 8) & 0xFF) / 255.0
    let b = CGFloat(val & 0xFF) / 255.0
    return NSColor(srgbRed: r, green: g, blue: b, alpha: 1.0)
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

var imageCache: [String: NSImage] = [:]
var imageFailed: Set<String> = []
var imageInFlight: Set<String> = []
let maxCachedImages = 256

func loadImage(_ urlStr: String, synchronous: Bool, canvas: NSView?) -> NSImage? {
    if let cached = imageCache[urlStr] { return cached }
    if imageFailed.contains(urlStr) { return nil }
    guard let url = URL(string: urlStr) else {
        imageFailed.insert(urlStr)
        return nil
    }
    var req = URLRequest(url: url, cachePolicy: .returnCacheDataElseLoad, timeoutInterval: 3.0)
    req.httpMethod = "GET"
    if synchronous {
        let sem = DispatchSemaphore(value: 0)
        var loaded: NSImage? = nil
        URLSession.shared.dataTask(with: req) { data, resp, _ in
            if let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode),
               let data = data, let img = NSImage(data: data) {
                loaded = img
            }
            sem.signal()
        }.resume()
        _ = sem.wait(timeout: .now() + 3.5)
        if let img = loaded {
            if imageCache.count >= maxCachedImages { imageCache.removeAll() }
            imageCache[urlStr] = img
        } else {
            imageFailed.insert(urlStr)
        }
        return loaded
    }
    if imageInFlight.contains(urlStr) { return nil }
    imageInFlight.insert(urlStr)
    URLSession.shared.dataTask(with: req) { data, resp, _ in
        var loaded: NSImage? = nil
        if let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode),
           let data = data, let img = NSImage(data: data) {
            loaded = img
        }
        DispatchQueue.main.async {
            imageInFlight.remove(urlStr)
            if let img = loaded {
                if imageCache.count >= maxCachedImages { imageCache.removeAll() }
                imageCache[urlStr] = img
            } else {
                imageFailed.insert(urlStr)
            }
            canvas?.needsDisplay = true
        }
    }.resume()
    return nil
}

func drawText(_ str: String, in rect: NSRect, size: CGFloat, weight: Int, color: NSColor, align: String, rtl: Bool) {
    let para = NSMutableParagraphStyle()
    let multiLine = rect.height >= size * 2.1
    para.lineBreakMode = multiLine ? .byWordWrapping : .byTruncatingTail
    para.baseWritingDirection = rtl ? .rightToLeft : .leftToRight
    if align == "middle" {
        para.alignment = .center
    } else {
        para.alignment = rtl ? .right : .left
    }
    let font = NSFont.systemFont(ofSize: max(size, 10.0), weight: fontWeight(weight))
    let attrs: [NSAttributedString.Key: Any] = [
        .font: font,
        .foregroundColor: color,
        .paragraphStyle: para
    ]
    let attr = NSAttributedString(string: str, attributes: attrs)
    if multiLine {
        attr.draw(with: rect, options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine])
    } else {
        let measured = attr.size()
        let dy = max(0.0, (rect.height - measured.height) * 0.5)
        let drawRect = NSRect(x: rect.minX, y: rect.minY + dy, width: rect.width, height: max(measured.height + 4.0, rect.height - dy))
        attr.draw(with: drawRect, options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine])
    }
}

final class PartAccessibilityElement: NSAccessibilityElement {
    private let partRect: NSRect
    private weak var hostView: NSView?

    init(parent: NSView, rect: NSRect, label: String) {
        self.hostView = parent
        self.partRect = rect
        super.init()
        setAccessibilityParent(parent)
        setAccessibilityRole(.button)
        setAccessibilityLabel(label)
    }

    override func accessibilityFrame() -> NSRect {
        guard let view = hostView, let window = view.window else { return .zero }
        let inWindow = view.convert(partRect, to: nil)
        return window.convertToScreen(inWindow)
    }

    override func accessibilityPerformPress() -> Bool {
        emit(["ev": "click", "x": partRect.midX, "y": partRect.midY])
        return true
    }
}

final class FlippedCanvas: NSView {
    var frameDTO: FrameDTO?
    var synchronousImages = false
    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }

    override func isAccessibilityElement() -> Bool { false }

    override func accessibilityChildren() -> [Any]? {
        guard let frame = frameDTO else { return [] }
        var items: [PartAccessibilityElement] = []
        for part in frame.parts where part.interactive {
            let label = (part.says?.isEmpty == false ? part.says : part.text) ?? part.kind
            let rect = NSRect(x: part.x, y: part.y, width: max(1, part.w), height: max(1, part.h))
            items.append(PartAccessibilityElement(parent: self, rect: rect, label: label))
        }
        return items
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let frame = frameDTO else { return }
        renderScene(frame, synchronousImages: synchronousImages || frame.savePng != nil, canvas: self)
    }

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
        default:
            if let chars = event.characters, !chars.isEmpty {
                emit(["ev": "text", "text": chars])
            }
        }
    }
}

final class WindowDelegate: NSObject, NSWindowDelegate {
    var lastSize = NSSize.zero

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

func renderScene(_ frame: FrameDTO, synchronousImages: Bool, canvas: NSView?) {
    guard let ctx = NSGraphicsContext.current else { return }
    ctx.imageInterpolation = .high
    for part in frame.parts {
        let rect = NSRect(x: part.x, y: part.y, width: max(0, part.w), height: max(0, part.h))
        let radius = min(CGFloat(part.r), min(rect.width, rect.height) * 0.5)
        let color = nsColor(part.color)
        switch part.kind {
        case "plate":
            let path = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)
            color.setFill()
            path.fill()
        case "picture":
            if let urlStr = part.url, let img = loadImage(urlStr, synchronous: synchronousImages, canvas: canvas), img.size.width > 0, img.size.height > 0 {
                ctx.saveGraphicsState()
                let clip = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)
                clip.addClip()
                let iw = img.size.width
                let ih = img.size.height
                let scale = max(rect.width / iw, rect.height / ih)
                let dw = iw * scale
                let dh = ih * scale
                let dx = rect.minX + (rect.width - dw) * 0.5
                let dy = rect.minY + (rect.height - dh) * 0.5
                // Flip image right-side up inside flipped coordinate space.
                var xf = AffineTransform()
                xf.translate(x: dx, y: dy + dh)
                xf.scale(x: 1.0, y: -1.0)
                (xf as NSAffineTransform).concat()
                img.draw(in: NSRect(x: 0, y: 0, width: dw, height: dh),
                         from: NSRect(origin: .zero, size: img.size),
                         operation: .sourceOver,
                         fraction: 1.0)
                ctx.restoreGraphicsState()
            } else if let fallback = part.says, !fallback.isEmpty {
                let inset = rect.insetBy(dx: 8, dy: 6)
                drawText(fallback, in: inset, size: min(15.0, max(12.0, rect.height * 0.14)), weight: 600, color: nsColor(part.focusColor), align: "middle", rtl: frame.rtl)
            }
        case "words":
            if let str = part.text, !str.isEmpty {
                drawText(str, in: rect, size: CGFloat(part.size ?? 16.0), weight: part.weight ?? 400, color: color, align: part.align ?? "start", rtl: frame.rtl)
            }
        case "caret":
            color.setFill()
            NSBezierPath(rect: NSRect(x: rect.minX, y: rect.minY, width: 2.0, height: rect.height)).fill()
        case "lockup":
            let sz = min(max(rect.height * 0.72, 16.0), 42.0)
            drawText(frame.title, in: rect, size: sz, weight: 800, color: color, align: "start", rtl: frame.rtl)
        default:
            break
        }
        if part.focused {
            let ring = NSBezierPath(roundedRect: rect.insetBy(dx: -2.0, dy: -2.0), xRadius: radius + 2.0, yRadius: radius + 2.0)
            ring.lineWidth = 2.0
            nsColor(part.focusColor).setStroke()
            ring.stroke()
        }
    }
}

func savePNG(_ frame: FrameDTO, to outPath: String) throws {
    let w = max(1, Int(frame.wide.rounded()))
    let h = max(1, Int(frame.high.rounded()))
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: w,
        pixelsHigh: h,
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
if args.contains("--oneshot") {
    let data = FileHandle.standardInput.readDataToEndOfFile()
    let frame = try JSONDecoder().decode(FrameDTO.self, from: data)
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

var hasSized = false
DispatchQueue.global(qos: .userInitiated).async {
    while let line = readLine() {
        guard let data = line.data(using: .utf8),
              let frame = try? JSONDecoder().decode(FrameDTO.self, from: data) else { continue }
        DispatchQueue.main.sync {
            if !hasSized {
                let targetSize = NSSize(width: frame.wide, height: frame.high)
                winDelegate.lastSize = targetSize
                win.setContentSize(targetSize)
                hasSized = true
            }
            if !frame.title.isEmpty {
                win.title = frame.title
            }
            canvas.frameDTO = frame
            canvas.needsDisplay = true
            canvas.displayIfNeeded()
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
}

impl Palette {
    fn load() -> Self {
        let value: serde_json::Value = serde_json::from_str(BRAND_JSON).unwrap_or_default();
        let name = value
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned();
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
        Self {
            name,
            colors,
            radii,
            font_body,
            font_display,
        }
    }

    fn color(&self, ink: Ink) -> &str {
        self.colors
            .get(ink.role())
            .map_or("#000000", String::as_str)
    }

    fn radius(&self, corner: Corner) -> f64 {
        corner
            .role()
            .and_then(|role| self.radii.get(role).copied())
            .unwrap_or(0.0)
    }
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
        let r = palette.radius(part.corner).min(part.rect.high / 2.0);
        let fill = palette.color(part.ink);
        match &part.mark {
            Mark::Plate => {
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="{fill}"/>"#,
                        part.rect.x, part.rect.y, part.rect.wide, part.rect.high, r
                    ),
                );
            }
            Mark::Picture { url } => {
                let clip_id = format!("clip-{idx}");
                let href = escape_xml(url);
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<defs><clipPath id="{clip_id}"><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}"/></clipPath></defs><image href="{href}" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" preserveAspectRatio="xMidYMid slice" clip-path="url(#{clip_id})"/>"#,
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
            Mark::Words {
                text,
                size,
                weight,
                letters,
                align,
            } => {
                let family = match letters.role() {
                    "display" => &palette.font_display,
                    _ => &palette.font_body,
                };
                let (x, anchor) = match (align, scene.rtl) {
                    (Align::Middle, _) => (part.rect.x + part.rect.wide / 2.0, "middle"),
                    (Align::Start, false) => (part.rect.x, "start"),
                    (Align::Start, true) => (part.rect.right(), "start"),
                };
                let y = part.rect.y + part.rect.high * 0.68;
                let escaped = escape_xml(text);
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<text x="{x:.1}" y="{y:.1}" fill="{fill}" font-family="{family}, system-ui, sans-serif" font-size="{size:.1}" font-weight="{weight}" text-anchor="{anchor}">{escaped}</text>"#
                    ),
                );
            }
            Mark::Caret => {
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<rect x="{:.1}" y="{:.1}" width="2" height="{:.1}" fill="{fill}"/>"#,
                        part.rect.x, part.rect.y, part.rect.high
                    ),
                );
            }
            Mark::Lockup => {
                let (x, anchor) = if scene.rtl {
                    (part.rect.right(), "start")
                } else {
                    (part.rect.x, "start")
                };
                let y = part.rect.y + part.rect.high * 0.72;
                let size = (part.rect.high * 0.68).clamp(16.0, 42.0);
                let brand = escape_xml(&palette.name);
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<text x="{x:.1}" y="{y:.1}" fill="{fill}" font-family="{}, system-ui, sans-serif" font-size="{size:.1}" font-weight="800" text-anchor="{anchor}">{brand}</text>"#,
                        palette.font_display
                    ),
                );
            }
        }
        if part.focused {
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

fn scene_to_painter_json(
    scene: &Scene,
    palette: &Palette,
    save_png: Option<&Path>,
    quit_after_save: bool,
) -> String {
    let focus_color = palette.color(Ink::Text);
    let parts: Vec<serde_json::Value> = scene
        .parts
        .iter()
        .map(|part| {
            let r = palette.radius(part.corner).min(part.rect.high / 2.0);
            let color = palette.color(part.ink);
            let interactive = part.touch.is_some();
            match &part.mark {
                Mark::Plate => serde_json::json!({
                    "kind": "plate",
                    "x": part.rect.x,
                    "y": part.rect.y,
                    "w": part.rect.wide,
                    "h": part.rect.high,
                    "r": r,
                    "color": color,
                    "says": part.says,
                    "interactive": interactive,
                    "focused": part.focused,
                    "focusColor": focus_color,
                }),
                Mark::Picture { url } => serde_json::json!({
                    "kind": "picture",
                    "x": part.rect.x,
                    "y": part.rect.y,
                    "w": part.rect.wide,
                    "h": part.rect.high,
                    "r": r,
                    "color": color,
                    "url": url,
                    "says": part.says,
                    "interactive": interactive,
                    "focused": part.focused,
                    "focusColor": focus_color,
                }),
                Mark::Words {
                    text,
                    size,
                    weight,
                    align,
                    ..
                } => serde_json::json!({
                    "kind": "words",
                    "x": part.rect.x,
                    "y": part.rect.y,
                    "w": part.rect.wide,
                    "h": part.rect.high,
                    "r": r,
                    "color": color,
                    "text": text,
                    "says": part.says,
                    "size": size,
                    "weight": weight,
                    "align": match align {
                        Align::Start => "start",
                        Align::Middle => "middle",
                    },
                    "interactive": interactive,
                    "focused": part.focused,
                    "focusColor": focus_color,
                }),
                Mark::Caret => serde_json::json!({
                    "kind": "caret",
                    "x": part.rect.x,
                    "y": part.rect.y,
                    "w": part.rect.wide,
                    "h": part.rect.high,
                    "r": 0.0,
                    "color": color,
                    "interactive": false,
                    "focused": false,
                    "focusColor": focus_color,
                }),
                Mark::Lockup => serde_json::json!({
                    "kind": "lockup",
                    "x": part.rect.x,
                    "y": part.rect.y,
                    "w": part.rect.wide,
                    "h": part.rect.high,
                    "r": 0.0,
                    "color": color,
                    "says": part.says,
                    "interactive": interactive,
                    "focused": part.focused,
                    "focusColor": focus_color,
                }),
            }
        })
        .collect();
    serde_json::json!({
        "wide": scene.window.wide,
        "high": scene.window.high,
        "rtl": scene.rtl,
        "title": palette.name,
        "parts": parts,
        "savePng": save_png.map(|p| p.to_string_lossy().to_string()),
        "quitAfterSave": quit_after_save,
    })
    .to_string()
}

#[cfg(target_os = "macos")]
fn ensure_macos_painter(cache_dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(cache_dir)?;
    let src_path = cache_dir.join("streams_macos_painter_v2.swift");
    let bin_path = cache_dir.join("streams_macos_painter_v2");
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

fn dispatch(host: &mut Host, surface: &mut Surface, asks: Vec<Ask>) -> Option<Duration> {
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
        let next = dispatch(host, surface, follow);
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

fn pump_network(host: &mut Host, surface: &mut Surface, ms: u64) -> Option<Instant> {
    let deadline = Instant::now() + Duration::from_millis(ms);
    let mut next_wake = None;
    while Instant::now() < deadline {
        let turn = host.wait(Duration::from_millis(80));
        next_wake = wake_deadline(turn.wake_in);
        let asks = surface.apply(&turn);
        if !asks.is_empty()
            && let Some(w) = dispatch(host, surface, asks)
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
    Ready { wid: i64, pid: i64 },
    Click { x: f64, y: f64 },
    Wheel { dy: f64 },
    Key(String),
    Rub,
    Text(String),
    Resize { wide: f64, high: f64 },
    Saved(String),
    Close,
    Eof,
}

fn parse_window_event(raw: &str) -> Option<WindowEvent> {
    let ev = serde_json::from_str::<serde_json::Value>(raw).ok()?;
    match ev.get("ev").and_then(serde_json::Value::as_str)? {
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
fn drive_window_loop<F>(
    host: &mut Host,
    surface: &mut Surface,
    mut window: Window,
    initial_wake: Option<Instant>,
    stop_on_saved: bool,
    ui_rx: &Receiver<WindowEvent>,
    mut on_frame: F,
) -> std::io::Result<()>
where
    F: FnMut(&Scene, bool) -> std::io::Result<bool>,
{
    let initial = surface.draw(window);
    if !on_frame(&initial, true)? {
        stop_host_playback(host);
        return Ok(());
    }

    let mut next_wake = initial_wake;
    let mut dirty = false;

    loop {
        let mut closed = false;
        while let Ok(ev) = ui_rx.try_recv() {
            match ev {
                WindowEvent::Ready { wid, pid } => {
                    println!("window_ready wid={wid} pid={pid}");
                    let _ = std::io::stdout().flush();
                }
                WindowEvent::Click { x, y } => {
                    let asks = surface.click(window, x, y);
                    if let Some(w) = dispatch(host, surface, asks) {
                        next_wake = wake_deadline(Some(w));
                    }
                    dirty = true;
                }
                WindowEvent::Wheel { dy } => {
                    surface.wheel(window, dy);
                    dirty = true;
                }
                WindowEvent::Key(k) => {
                    let asks = surface.key(&k);
                    if let Some(w) = dispatch(host, surface, asks) {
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
                                if let Some(w) = dispatch(host, surface, asks) {
                                    next_wake = wake_deadline(Some(w));
                                }
                                continue;
                            }
                        }
                        surface.typed(ch);
                    }
                    dirty = true;
                }
                WindowEvent::Resize { wide, high } => {
                    if (window.wide - wide).abs() >= 1.0 || (window.high - high).abs() >= 1.0 {
                        window = Window::new(wide, high);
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

        if dirty {
            let next_scene = surface.draw(window);
            dirty = false;
            if !on_frame(&next_scene, false)? {
                stop_host_playback(host);
                break;
            }
        }

        let wait_for = next_wake.map(|deadline| deadline.saturating_duration_since(Instant::now()));
        if let Some(turn) = host.wait_or_idle(wait_for) {
            next_wake = wake_deadline(turn.wake_in);
            let had_update = turn_has_surface_update(&turn);
            let follow = surface.apply(&turn);
            let had_follow = !follow.is_empty();
            if had_follow && let Some(w) = dispatch(host, surface, follow) {
                next_wake = wake_deadline(Some(w));
            }
            if had_update || had_follow {
                dirty = true;
            }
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
    let result = drive_window_loop(
        host,
        surface,
        window,
        initial_wake,
        capture_out.is_some(),
        &ui_rx,
        |scene, is_first| {
            frame_index += 1;
            let frame_path =
                capture_frames_dir.map(|dir| dir.join(format!("frame-{frame_index:03}.png")));
            let save = if is_first && capture_out.is_some() {
                capture_out
            } else {
                frame_path.as_deref()
            };
            let quit_after = is_first && capture_out.is_some();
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
            let payload = scene_to_painter_json(scene, palette, save, quit_after);
            if writeln!(to_win, "{payload}").is_err() || to_win.flush().is_err() {
                return Ok(false);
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

    let painter_dir = std::env::temp_dir().join("streams-desktop-macos-painter");
    let settings = Settings {
        server,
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
    let palette = Palette::load();
    let mut window = Window::new(width, height);

    let initial = host.step(Vec::new());
    let asks = surface.apply(&initial);
    dispatch(&mut host, &mut surface, asks);
    dispatch(&mut host, &mut surface, vec![Surface::speak(&lang)]);
    let mut initial_wake = pump_network(&mut host, &mut surface, 650);

    if let Some(target) = route {
        dispatch(&mut host, &mut surface, vec![Ask::Go(target)]);
        initial_wake = pump_network(&mut host, &mut surface, 700);
    }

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
        if let Err(err) = write_png(out, &scene, &palette, &painter_dir) {
            eprintln!("error: failed to write png: {err}");
            std::process::exit(1);
        }
        println!("wrote_png={}", out.display());
    }

    #[cfg(target_os = "macos")]
    if window_mode
        && let Err(err) = run_macos_window(
            &mut host,
            &mut surface,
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
        let stdin = std::io::stdin();
        for line in stdin.lock().lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed == "quit" || trimmed == "exit" {
                break;
            }
            if let Some(path) = trimmed.strip_prefix("go ") {
                dispatch(&mut host, &mut surface, vec![Ask::Go(path.to_owned())]);
                pump_network(&mut host, &mut surface, 550);
            } else if let Some(key) = trimmed.strip_prefix("key ") {
                let asks = surface.key(key);
                dispatch(&mut host, &mut surface, asks);
                pump_network(&mut host, &mut surface, 450);
            } else if let Some(text) = trimmed.strip_prefix("type ") {
                for ch in text.chars() {
                    surface.typed(ch);
                }
            } else if let Some(words) = trimmed.strip_prefix("press ") {
                let asks = press_words(&mut surface, window, words);
                dispatch(&mut host, &mut surface, asks);
                pump_network(&mut host, &mut surface, 550);
            } else if let Some(coords) = trimmed.strip_prefix("click ") {
                let nums: Vec<f64> = coords
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if nums.len() == 2 {
                    let asks = surface.click(window, nums[0], nums[1]);
                    dispatch(&mut host, &mut surface, asks);
                    pump_network(&mut host, &mut surface, 550);
                }
            } else if let Some(dy) = trimmed.strip_prefix("wheel ") {
                if let Ok(delta) = dy.parse::<f64>() {
                    surface.wheel(window, delta);
                }
            } else if let Some(dims) = trimmed.strip_prefix("size ") {
                let nums: Vec<f64> = dims
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if nums.len() == 2 {
                    window = Window::new(nums[0], nums[1]);
                }
            } else if let Some(code) = trimmed.strip_prefix("lang ") {
                dispatch(&mut host, &mut surface, vec![Surface::speak(code)]);
                pump_network(&mut host, &mut surface, 450);
            } else if let Some(times) = trimmed.strip_prefix("clock ") {
                let nums: Vec<u64> = times
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if nums.len() == 2 {
                    surface.clock(nums[0], nums[1]);
                }
            } else if let Some(ms) = trimmed.strip_prefix("wait ") {
                if let Ok(n) = ms.parse::<u64>() {
                    pump_network(&mut host, &mut surface, n);
                }
            } else if let Some(target) = trimmed.strip_prefix("svg ") {
                let scene = surface.draw(window);
                let _ = write_svg(Path::new(target), &scene, &palette);
                println!("wrote={target}");
            } else if let Some(target) = trimmed.strip_prefix("png ") {
                let scene = surface.draw(window);
                let _ = write_png(Path::new(target), &scene, &palette, &painter_dir);
                println!("wrote_png={target}");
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
        dispatch(&mut host, &mut surface, asks);
        let ready = host.wait(Duration::from_millis(20));
        let asks = surface.apply(&ready);
        dispatch(&mut host, &mut surface, asks);
        let initial_wake = dispatch(
            &mut host,
            &mut surface,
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
                .any(|(_, _, words)| words.iter().any(|w| w.contains("0:04"))),
            "autonomous loop must advance playback clock without UI input; saw frames={frames:?}"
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

        let _ = std::fs::remove_dir_all(&dir);
    }
}
