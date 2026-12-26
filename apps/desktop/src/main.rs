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
use std::time::Duration;

use contract::core_msg::{Event, EventBody};
use desktop::surfaces::scene::{Align, Corner, Ink, Mark, Scene};
use desktop::{Ask, Host, Settings, Surface, Window, server_from_deployment};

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

var imageCache: [String: NSImage?] = [:]

func loadImage(_ urlStr: String) -> NSImage? {
    if let cached = imageCache[urlStr] { return cached }
    guard let url = URL(string: urlStr) else {
        imageCache[urlStr] = nil
        return nil
    }
    var req = URLRequest(url: url, cachePolicy: .returnCacheDataElseLoad, timeoutInterval: 3.0)
    req.httpMethod = "GET"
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
    imageCache[urlStr] = loaded
    return loaded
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

final class FlippedCanvas: NSView {
    var frameDTO: FrameDTO?
    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }

    override func draw(_ dirtyRect: NSRect) {
        guard let frame = frameDTO else { return }
        renderScene(frame)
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

func emit(_ obj: [String: Any]) {
    if let data = try? JSONSerialization.data(withJSONObject: obj),
       let line = String(data: data, encoding: .utf8) {
        FileHandle.standardOutput.write((line + "\n").data(using: .utf8)!)
    }
}

func renderScene(_ frame: FrameDTO) {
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
            if let urlStr = part.url, let img = loadImage(urlStr), img.size.width > 0, img.size.height > 0 {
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
        throw NSError(domain: "StreamsPainter", code: 1)
    }
    let canvas = FlippedCanvas(frame: NSRect(x: 0, y: 0, width: CGFloat(w), height: CGFloat(h)))
    canvas.frameDTO = frame
    canvas.cacheDisplay(in: canvas.bounds, to: rep)
    guard let png = rep.representation(using: .png, properties: [:]) else {
        throw NSError(domain: "StreamsPainter", code: 2)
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
win.contentView = canvas
win.title = "Streams"
win.makeKeyAndOrderFront(nil)
win.makeFirstResponder(canvas)
app.activate(ignoringOtherApps: true)

DispatchQueue.global(qos: .userInitiated).async {
    while let line = readLine() {
        guard let data = line.data(using: .utf8),
              let frame = try? JSONDecoder().decode(FrameDTO.self, from: data) else { continue }
        DispatchQueue.main.sync {
            let targetSize = NSSize(width: frame.wide, height: frame.high)
            if abs(win.contentLayoutRect.width - targetSize.width) > 1 || abs(win.contentLayoutRect.height - targetSize.height) > 1 {
                win.setContentSize(targetSize)
            }
            win.title = frame.title.isEmpty ? "Streams" : frame.title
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
            match &part.mark {
                Mark::Plate => serde_json::json!({
                    "kind": "plate",
                    "x": part.rect.x,
                    "y": part.rect.y,
                    "w": part.rect.wide,
                    "h": part.rect.high,
                    "r": r,
                    "color": color,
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
                    "size": size,
                    "weight": weight,
                    "align": match align {
                        Align::Start => "start",
                        Align::Middle => "middle",
                    },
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
    let src_path = cache_dir.join("streams_macos_painter_v1.swift");
    let bin_path = cache_dir.join("streams_macos_painter_v1");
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

fn dispatch(host: &mut Host, surface: &mut Surface, asks: Vec<Ask>) {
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
                    action: contract::core_msg::Action::Request {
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
                    action: contract::core_msg::Action::Request { method, path, body },
                },
            }),
            Ask::Page { .. } | Ask::Local(_) => {}
        }
    }
    if !events.is_empty() {
        let turn = host.step(events);
        let follow = surface.apply(&turn);
        if !follow.is_empty() {
            dispatch(host, surface, follow);
        }
    }
}

fn pump_network(host: &mut Host, surface: &mut Surface, ms: u64) {
    let deadline = std::time::Instant::now() + Duration::from_millis(ms);
    while std::time::Instant::now() < deadline {
        let turn = host.wait(Duration::from_millis(80));
        let asks = surface.apply(&turn);
        if !asks.is_empty() {
            dispatch(host, surface, asks);
        }
    }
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
fn run_macos_window(
    host: &mut Host,
    surface: &mut Surface,
    palette: &Palette,
    window: Window,
    painter_dir: &Path,
    capture_out: Option<&Path>,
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

    let initial = surface.draw(window);
    let line = scene_to_painter_json(&initial, palette, capture_out, capture_out.is_some());
    writeln!(to_win, "{line}")?;
    to_win.flush()?;

    let reader = BufReader::new(from_win);
    for raw in reader.lines().map_while(Result::ok) {
        let Ok(ev) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        match ev.get("ev").and_then(serde_json::Value::as_str) {
            Some("click") => {
                let x = ev
                    .get("x")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.0);
                let y = ev
                    .get("y")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.0);
                let asks = surface.click(window, x, y);
                dispatch(host, surface, asks);
                pump_network(host, surface, 220);
            }
            Some("wheel") => {
                let dy = ev
                    .get("dy")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.0);
                surface.wheel(window, dy);
            }
            Some("key") => {
                if let Some(k) = ev.get("key").and_then(serde_json::Value::as_str) {
                    let asks = surface.key(k);
                    dispatch(host, surface, asks);
                    pump_network(host, surface, 220);
                }
            }
            Some("rub") => surface.rubbed(),
            Some("text") => {
                if let Some(t) = ev.get("text").and_then(serde_json::Value::as_str) {
                    for ch in t.chars() {
                        if ch == ' ' {
                            let asks = surface.key(" ");
                            if !asks.is_empty() {
                                dispatch(host, surface, asks);
                                pump_network(host, surface, 120);
                                continue;
                            }
                        }
                        surface.typed(ch);
                    }
                }
            }
            Some("saved") => {
                if let Some(p) = ev.get("path").and_then(serde_json::Value::as_str) {
                    println!("window_captured={p}");
                }
                if capture_out.is_some() {
                    break;
                }
            }
            _ => {}
        }
        let turn = host.drain();
        let follow = surface.apply(&turn);
        if !follow.is_empty() {
            dispatch(host, surface, follow);
        }
        let next_scene = surface.draw(window);
        let payload = scene_to_painter_json(&next_scene, palette, None, false);
        if writeln!(to_win, "{payload}").is_err() || to_win.flush().is_err() {
            break;
        }
    }
    let _ = child.wait();
    Ok(())
}

fn main() {
    let mut server = std::env::var("STREAMS_SERVER").ok();
    let mut data_dir = std::env::temp_dir().join("streams-desktop-run");
    let mut width = 1280.0_f64;
    let mut height = 800.0_f64;
    let mut lang = String::from("en");
    let mut route: Option<String> = None;
    let mut svg_out: Option<PathBuf> = None;
    let mut png_out: Option<PathBuf> = None;
    let mut window_mode = false;
    let mut window_capture: Option<PathBuf> = None;
    let mut interactive = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--server" => server = args.next(),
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
            "--interactive" => interactive = true,
            _ => {}
        }
    }

    let server = server
        .or_else(|| server_from_deployment(Path::new(".")).ok())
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
    pump_network(&mut host, &mut surface, 650);

    if let Some(target) = route {
        dispatch(&mut host, &mut surface, vec![Ask::Go(target)]);
        pump_network(&mut host, &mut surface, 700);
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
            &painter_dir,
            window_capture.as_deref(),
        )
    {
        eprintln!("error: macOS window failed: {err}");
        std::process::exit(1);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window_mode, window_capture);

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
