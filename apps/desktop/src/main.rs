//! Runnable native desktop host binary over `libdesktop`.
//!
//! Steps the real native `Host` + `Surface`, resolves brand roles from `brand.json`, supports an
//! interactive stdin loop (`go`, `key`, `type`, `press`, `svg`, `quit`), and writes a
//! self-contained SVG rendering of any `Scene` without adding any external GUI dependencies.

use std::collections::BTreeMap;
use std::io::{BufRead as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use contract::core_msg::{Event, EventBody};
use desktop::surfaces::scene::{Align, Corner, Ink, Mark, Scene};
use desktop::{Ask, Host, Settings, Surface, Window, server_from_deployment};

const BRAND_JSON: &str = include_str!("../../../brand.json");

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
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}">"#,
        scene.window.wide, scene.window.high, scene.window.wide, scene.window.high
    );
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
                let (x, anchor) = match align {
                    Align::Start => (part.rect.x, "start"),
                    Align::Middle => (part.rect.x + part.rect.wide / 2.0, "middle"),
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
                let x = part.rect.x;
                let y = part.rect.y + part.rect.high * 0.72;
                let size = (part.rect.high * 0.68).clamp(16.0, 42.0);
                let brand = escape_xml(&palette.name);
                let _ = std::fmt::Write::write_fmt(
                    &mut out,
                    format_args!(
                        r#"<text x="{x:.1}" y="{y:.1}" fill="{fill}" font-family="{}, system-ui, sans-serif" font-size="{size:.1}" font-weight="800">{brand}</text>"#,
                        palette.font_display
                    ),
                );
            }
        }
    }
    out.push_str("</svg>");
    out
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
            Ask::Page { .. } => {}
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

fn main() {
    let mut server = std::env::var("STREAMS_SERVER").ok();
    let mut data_dir = std::env::temp_dir().join("streams-desktop-run");
    let mut width = 1280.0_f64;
    let mut height = 800.0_f64;
    let mut route: Option<String> = None;
    let mut svg_out: Option<PathBuf> = None;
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
            "--route" => route = args.next(),
            "--svg" => svg_out = args.next().map(PathBuf::from),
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
    let window = Window::new(width, height);

    let initial = host.step(Vec::new());
    let asks = surface.apply(&initial);
    dispatch(&mut host, &mut surface, asks);
    dispatch(&mut host, &mut surface, vec![Surface::speak("en")]);
    pump_network(&mut host, &mut surface, 600);

    if let Some(target) = route {
        dispatch(&mut host, &mut surface, vec![Ask::Go(target)]);
        pump_network(&mut host, &mut surface, 700);
    }

    let scene = surface.draw(window);
    println!("face={:?} parts={}", surface.face(), scene.parts.len());

    if let Some(out) = &svg_out {
        if let Err(err) = write_svg(out, &scene, &palette) {
            eprintln!("error: failed to write svg: {err}");
            std::process::exit(1);
        }
        println!("wrote={}", out.display());
    }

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
                pump_network(&mut host, &mut surface, 500);
            } else if let Some(key) = trimmed.strip_prefix("key ") {
                let asks = surface.key(key);
                dispatch(&mut host, &mut surface, asks);
                pump_network(&mut host, &mut surface, 250);
            } else if let Some(text) = trimmed.strip_prefix("type ") {
                for ch in text.chars() {
                    surface.typed(ch);
                }
            } else if let Some(target) = trimmed.strip_prefix("svg ") {
                let scene = surface.draw(window);
                let _ = write_svg(Path::new(target), &scene, &palette);
                println!("wrote={target}");
            }
            let scene = surface.draw(window);
            println!("face={:?} parts={}", surface.face(), scene.parts.len());
        }
    }
}
