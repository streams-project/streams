#![forbid(unsafe_code)]

//! Safe integer pixel drawing, crisp 5x7 bitmap font, chalk-brush & focus-ring primitives.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::types::{HEIGHT, PIXELS, WIDTH};

pub type FrameBuf = [AtomicU32; PIXELS];

#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_le_bytes([r, g, b, a])
}

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    rgba(r, g, b, 255)
}

#[inline]
pub fn blend_pixel(dst: u32, src: u32, alpha: u8) -> u32 {
    if alpha == 0 {
        return dst;
    }
    if alpha == 255 {
        return src;
    }
    let a = alpha as u32;
    let inv = 255 - a;
    let dr = dst & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = (dst >> 16) & 0xFF;
    let sr = src & 0xFF;
    let sg = (src >> 8) & 0xFF;
    let sb = (src >> 16) & 0xFF;
    let r = (sr * a + dr * inv) >> 8;
    let g = (sg * a + dg * inv) >> 8;
    let b = (sb * a + db * inv) >> 8;
    0xFF00_0000 | (b << 16) | (g << 8) | r
}

#[inline]
pub fn put_px(buf: &FrameBuf, x: i32, y: i32, color: u32) {
    if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
        buf[(y * WIDTH + x) as usize].store(color, Ordering::Relaxed);
    }
}

#[inline]
pub fn put_px_alpha(buf: &FrameBuf, x: i32, y: i32, color: u32, alpha: u8) {
    if alpha == 0 || !(0..WIDTH).contains(&x) || !(0..HEIGHT).contains(&y) {
        return;
    }
    let idx = (y * WIDTH + x) as usize;
    if alpha == 255 {
        buf[idx].store(color, Ordering::Relaxed);
    } else {
        let dst = buf[idx].load(Ordering::Relaxed);
        buf[idx].store(blend_pixel(dst, color, alpha), Ordering::Relaxed);
    }
}

#[inline]
pub fn add_px_rgb(buf: &FrameBuf, x: i32, y: i32, ar: u32, ag: u32, ab: u32) {
    if !(0..WIDTH).contains(&x) || !(0..HEIGHT).contains(&y) {
        return;
    }
    let idx = (y * WIDTH + x) as usize;
    let dst = buf[idx].load(Ordering::Relaxed);
    let r = ((dst & 0xFF) + ar).min(255);
    let g = (((dst >> 8) & 0xFF) + ag).min(255);
    let b = (((dst >> 16) & 0xFF) + ab).min(255);
    buf[idx].store(0xFF00_0000 | (b << 16) | (g << 8) | r, Ordering::Relaxed);
}

pub fn fill_rect(buf: &FrameBuf, x0: i32, y0: i32, w: i32, h: i32, color: u32) {
    let sx = x0.clamp(0, WIDTH) as usize;
    let ex = (x0 + w).clamp(0, WIDTH) as usize;
    let sy = y0.clamp(0, HEIGHT);
    let ey = (y0 + h).clamp(0, HEIGHT);
    if sx >= ex {
        return;
    }
    for y in sy..ey {
        let row = (y * WIDTH) as usize;
        for px in &buf[(row + sx)..(row + ex)] {
            px.store(color, Ordering::Relaxed);
        }
    }
}

pub fn fill_rect_alpha(buf: &FrameBuf, x0: i32, y0: i32, w: i32, h: i32, color: u32, alpha: u8) {
    if alpha == 0 {
        return;
    }
    if alpha == 255 {
        fill_rect(buf, x0, y0, w, h, color);
        return;
    }
    let sx = x0.clamp(0, WIDTH) as usize;
    let ex = (x0 + w).clamp(0, WIDTH) as usize;
    let sy = y0.clamp(0, HEIGHT);
    let ey = (y0 + h).clamp(0, HEIGHT);
    if sx >= ex {
        return;
    }
    // SWAR packed R/B + G blend hoisted outside loops for low WASM fuel.
    let a = alpha as u32;
    let inv = 255 - a;
    let rb_src = (color & 0x00FF_00FF) * a;
    let g_src = ((color >> 8) & 0xFF) * a;
    for y in sy..ey {
        let row = (y * WIDTH) as usize;
        for px in &buf[(row + sx)..(row + ex)] {
            let dst = px.load(Ordering::Relaxed);
            let rb = ((rb_src + (dst & 0x00FF_00FF) * inv) >> 8) & 0x00FF_00FF;
            let g = (g_src + ((dst >> 8) & 0xFF) * inv) & 0xFF00;
            px.store(0xFF00_0000 | rb | g, Ordering::Relaxed);
        }
    }
}

pub fn stroke_rect(buf: &FrameBuf, x0: i32, y0: i32, w: i32, h: i32, color: u32) {
    if w <= 0 || h <= 0 {
        return;
    }
    fill_rect(buf, x0, y0, w, 1, color);
    fill_rect(buf, x0, y0 + h - 1, w, 1, color);
    fill_rect(buf, x0, y0, 1, h, color);
    fill_rect(buf, x0 + w - 1, y0, 1, h, color);
}

pub fn fill_pill(buf: &FrameBuf, x0: i32, y0: i32, w: i32, h: i32, color: u32, alpha: u8) {
    if w <= 2 || h <= 2 {
        fill_rect_alpha(buf, x0, y0, w, h, color, alpha);
        return;
    }
    fill_rect_alpha(buf, x0 + 1, y0, w - 2, 1, color, alpha);
    fill_rect_alpha(buf, x0, y0 + 1, w, h - 2, color, alpha);
    fill_rect_alpha(buf, x0 + 1, y0 + h - 1, w - 2, 1, color, alpha);
}

pub fn stroke_pill(buf: &FrameBuf, x0: i32, y0: i32, w: i32, h: i32, color: u32) {
    if w <= 2 || h <= 2 {
        stroke_rect(buf, x0, y0, w, h, color);
        return;
    }
    fill_rect(buf, x0 + 1, y0, w - 2, 1, color);
    fill_rect(buf, x0 + 1, y0 + h - 1, w - 2, 1, color);
    fill_rect(buf, x0, y0 + 1, 1, h - 2, color);
    fill_rect(buf, x0 + w - 1, y0 + 1, 1, h - 2, color);
}

/// Small downward-pointing speaker bubble tail anchored at `(tip_x, top_y)`.
pub fn draw_bubble_tail(
    buf: &FrameBuf,
    tip_x: i32,
    top_y: i32,
    fill: u32,
    border: Option<u32>,
    alpha: u8,
) {
    fill_rect_alpha(buf, tip_x - 2, top_y, 5, 1, fill, alpha);
    fill_rect_alpha(buf, tip_x - 1, top_y + 1, 3, 1, fill, alpha);
    put_px_alpha(buf, tip_x, top_y + 2, fill, alpha);
    if let Some(bc) = border {
        put_px(buf, tip_x - 2, top_y, bc);
        put_px(buf, tip_x + 2, top_y, bc);
        put_px(buf, tip_x - 1, top_y + 1, bc);
        put_px(buf, tip_x + 1, top_y + 1, bc);
        put_px(buf, tip_x, top_y + 2, bc);
    }
}

pub fn draw_line(buf: &FrameBuf, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: u32) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut steps = 0;
    while steps < 512 {
        put_px(buf, x0, y0, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
        steps += 1;
    }
}

pub fn draw_circle_outline(buf: &FrameBuf, cx: i32, cy: i32, r: i32, color: u32, alpha: u8) {
    if r <= 0 {
        return;
    }
    let mut x = r;
    let mut y = 0;
    let mut err = 1 - x;
    while x >= y {
        put_px_alpha(buf, cx + x, cy + y, color, alpha);
        put_px_alpha(buf, cx + y, cy + x, color, alpha);
        put_px_alpha(buf, cx - y, cy + x, color, alpha);
        put_px_alpha(buf, cx - x, cy + y, color, alpha);
        put_px_alpha(buf, cx - x, cy - y, color, alpha);
        put_px_alpha(buf, cx - y, cy - x, color, alpha);
        put_px_alpha(buf, cx + y, cy - x, color, alpha);
        put_px_alpha(buf, cx + x, cy - y, color, alpha);
        y += 1;
        if err < 0 {
            err += 2 * y + 1;
        } else {
            x -= 1;
            err += 2 * (y - x) + 1;
        }
    }
}

pub fn fill_circle(buf: &FrameBuf, cx: i32, cy: i32, r: i32, color: u32, alpha: u8) {
    let r2 = r * r;
    for dy in -r..=r {
        let mut span = 0;
        while span * span + dy * dy <= r2 {
            span += 1;
        }
        span -= 1;
        if span >= 0 {
            fill_rect_alpha(buf, cx - span, cy + dy, span * 2 + 1, 1, color, alpha);
        }
    }
}

/// Additive warm/tinted radial glow (clamped tightly to radius for low fuel).
pub fn draw_radial_glow(
    buf: &FrameBuf,
    cx: i32,
    cy: i32,
    r: i32,
    rgb_tuple: (u32, u32, u32),
    strength: u32,
) {
    let (cr, cg, cb) = rgb_tuple;
    let r2 = r * r;
    if r2 <= 0 {
        return;
    }
    let inv_r2 = (strength << 16) / (r2 as u32);
    let sx = (cx - r).max(0);
    let ex = (cx + r).min(WIDTH - 1);
    let sy = (cy - r).max(0);
    let ey = (cy + r).min(HEIGHT - 1);
    for y in sy..=ey {
        let dy = y - cy;
        let dy2 = dy * dy;
        let row = (y * WIDTH) as usize;
        for x in sx..=ex {
            let dx = x - cx;
            let d2 = dx * dx + dy2;
            if d2 < r2 {
                let falloff = (((r2 - d2) as u32) * inv_r2) >> 16;
                let px = &buf[row + x as usize];
                let dst = px.load(Ordering::Relaxed);
                let nr = ((dst & 0xFF) + ((cr * falloff) >> 8)).min(255);
                let ng = (((dst >> 8) & 0xFF) + ((cg * falloff) >> 8)).min(255);
                let nb = (((dst >> 16) & 0xFF) + ((cb * falloff) >> 8)).min(255);
                px.store(0xFF00_0000 | (nb << 16) | (ng << 8) | nr, Ordering::Relaxed);
            }
        }
    }
}

/// Vertical-streaked white dry-brush / chalk hover swath behind darkened menu labels.
pub fn draw_dry_brush_swath(buf: &FrameBuf, x0: i32, y0: i32, w: i32, h: i32, tick: u32) {
    let base = rgb(0xEC, 0xEC, 0xE7);
    let streak = rgb(0xC8, 0xC9, 0xC2);
    for dy in 0..h {
        let jitter = (((dy * 37 + (tick as i32 / 8) * 13) ^ (dy << 2)) & 3) - 1;
        let row_x = x0 + jitter;
        let row_w = w - jitter.abs();
        let alpha = if dy == 0 || dy == h - 1 { 175 } else { 235 };
        fill_rect_alpha(buf, row_x, y0 + dy, row_w, 1, base, alpha);
        if (dy & 1) == 0 && row_w > 8 {
            let notch = ((dy * 19 + 7) % (row_w - 4)).abs();
            fill_rect_alpha(buf, row_x + notch, y0 + dy, 3, 1, streak, 160);
        }
    }
}

/// Double concentric hand-drawn circular focus halo (for START & SUBTITLES checkbox).
pub fn draw_double_focus_rings(
    buf: &FrameBuf,
    cx: i32,
    cy: i32,
    base_r: i32,
    tick: u32,
    color: u32,
) {
    let pulse = ((tick / 12) % 4) as i32;
    let r1 = base_r + if pulse == 1 { 1 } else { 0 };
    let r2 = base_r + 3 + if pulse == 2 { 1 } else { 0 };
    draw_circle_outline(buf, cx, cy, r1, color, 225);
    draw_circle_outline(buf, cx, cy, r2, color, 150);
}

/// Rotating crescent arc spinner for `SAVING...` indicator.
pub fn draw_spinner(buf: &FrameBuf, cx: i32, cy: i32, r: i32, tick: u32, color: u32) {
    const DIRS: [(i32, i32); 8] = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ];
    let head = ((tick / 4) % 8) as usize;
    for k in 0..5usize {
        let idx = (head + 8 - k) % 8;
        let (dx, dy) = DIRS[idx];
        let alpha = (240 - k * 42) as u8;
        put_px_alpha(buf, cx + dx * r / 2, cy + dy * r / 2, color, alpha);
        put_px_alpha(
            buf,
            cx + dx * (r - 1) / 2,
            cy + dy * (r - 1) / 2,
            color,
            alpha,
        );
    }
}

/// Crisp 5x7 bitmap glyph rows (ASCII 32..=95; lowercase folds to uppercase).
/// Every character uses explicit 5-column symmetry so M, W, N, R, K, Q, 0-9 read cleanly.
const GLYPHS_5X7: [[u8; 7]; 64] = [
    [0, 0, 0, 0, 0, 0, 0],                                     // ' ' (32)
    [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100], // '!'
    [0b01010, 0b01010, 0b01010, 0, 0, 0, 0],                   // '"'
    [
        0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010,
    ], // '#'
    [
        0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100,
    ], // '$'
    [
        0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011,
    ], // '%'
    [
        0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101,
    ], // '&'
    [0b00100, 0b00100, 0b01000, 0, 0, 0, 0],                   // '\''
    [
        0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010,
    ], // '('
    [
        0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000,
    ], // ')'
    [
        0b00100, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00100,
    ], // '*'
    [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0], // '+'
    [0b00000, 0b00000, 0, 0, 0, 0b00100, 0b01000],             // ','
    [0b00000, 0b00000, 0, 0b11111, 0, 0, 0],                   // '-'
    [0b00000, 0b00000, 0, 0, 0, 0b00100, 0],                   // '.'
    [0b00001, 0b00010, 0b00100, 0b00100, 0b01000, 0b10000, 0], // '/'
    [
        0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
    ], // '0'
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ], // '1'
    [
        0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
    ], // '2'
    [
        0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
    ], // '3'
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ], // '4'
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ], // '5'
    [
        0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ], // '6'
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ], // '7'
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ], // '8'
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
    ], // '9'
    [0b00000, 0b00100, 0, 0, 0, 0b00100, 0],                   // ':'
    [0b00000, 0b00100, 0, 0, 0, 0b00100, 0b01000],             // ';'
    [
        0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010,
    ], // '<'
    [0b00000, 0b00000, 0b11111, 0, 0b11111, 0, 0],             // '='
    [
        0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000,
    ], // '>'
    [0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0, 0b00100], // '?'
    [
        0b01110, 0b10001, 0b10111, 0b10101, 0b10111, 0b10000, 0b01110,
    ], // '@'
    [
        0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
    ], // 'A'
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
    ], // 'B'
    [
        0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
    ], // 'C'
    [
        0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
    ], // 'D'
    [
        0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
    ], // 'E'
    [
        0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
    ], // 'F'
    [
        0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
    ], // 'G'
    [
        0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
    ], // 'H'
    [
        0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ], // 'I'
    [
        0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
    ], // 'J'
    [
        0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
    ], // 'K'
    [
        0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
    ], // 'L'
    [
        0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
    ], // 'M'
    [
        0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
    ], // 'N'
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ], // 'O'
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
    ], // 'P'
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
    ], // 'Q'
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
    ], // 'R'
    [
        0b01110, 0b10001, 0b10000, 0b01110, 0b00001, 0b10001, 0b01110,
    ], // 'S'
    [
        0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
    ], // 'T'
    [
        0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ], // 'U'
    [
        0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b01010, 0b00100,
    ], // 'V'
    [
        0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
    ], // 'W'
    [
        0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
    ], // 'X'
    [
        0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
    ], // 'Y'
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
    ], // 'Z'
    [
        0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110,
    ], // '['
    [0b10000, 0b01000, 0b00100, 0b00100, 0b00010, 0b00001, 0], // '\'
    [
        0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110,
    ], // ']'
    [0b00100, 0b01010, 0b10001, 0, 0, 0, 0],                   // '^'
    [0b00000, 0b00000, 0, 0, 0, 0, 0b11111],                   // '_'
];

#[inline]
fn glyph_index(b: u8) -> usize {
    let up = if b.is_ascii_lowercase() { b - 32 } else { b };
    if (32..=95).contains(&up) {
        (up - 32) as usize
    } else {
        0
    }
}

pub fn text_width(s: &str, scale: i32) -> i32 {
    let len = s.len() as i32;
    if len == 0 { 0 } else { len * 6 * scale - scale }
}

pub fn draw_text_scaled(
    buf: &FrameBuf,
    x: i32,
    y: i32,
    s: &str,
    color: u32,
    scale: i32,
    alpha: u8,
) {
    let mut cx = x;
    let adv = 6 * scale;
    for b in s.bytes() {
        let rows = GLYPHS_5X7[glyph_index(b)];
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits & (0b10000 >> rx)) != 0 {
                    if scale == 1 && alpha == 255 {
                        put_px(buf, cx + rx, y + ry as i32, color);
                    } else if scale == 1 {
                        put_px_alpha(buf, cx + rx, y + ry as i32, color, alpha);
                    } else {
                        fill_rect_alpha(
                            buf,
                            cx + rx * scale,
                            y + (ry as i32) * scale,
                            scale,
                            scale,
                            color,
                            alpha,
                        );
                    }
                }
            }
        }
        cx += adv;
    }
}

#[inline]
pub fn draw_text(buf: &FrameBuf, x: i32, y: i32, s: &str, color: u32) {
    draw_text_scaled(buf, x, y, s, color, 1, 255);
}

pub fn draw_text_centered(
    buf: &FrameBuf,
    cx: i32,
    y: i32,
    s: &str,
    color: u32,
    scale: i32,
    alpha: u8,
) {
    let w = text_width(s, scale);
    draw_text_scaled(buf, cx - w / 2, y, s, color, scale, alpha);
}

/// Word-wraps `s` up to `max_cols` characters per line and draws `max_lines`. Returns lines drawn.
pub fn draw_text_wrapped(
    buf: &FrameBuf,
    x: i32,
    y: i32,
    s: &str,
    max_cols: usize,
    max_lines: usize,
    color: u32,
) -> usize {
    let bytes = s.as_bytes();
    let mut start = 0usize;
    let mut line_idx = 0usize;
    while start < bytes.len() && line_idx < max_lines {
        while start < bytes.len() && bytes[start] == b' ' {
            start += 1;
        }
        if start >= bytes.len() {
            break;
        }
        let mut end = (start + max_cols).min(bytes.len());
        if end < bytes.len() {
            let mut back = end;
            while back > start && bytes[back] != b' ' {
                back -= 1;
            }
            if back > start {
                end = back;
            }
        }
        if let Ok(slice) = core::str::from_utf8(&bytes[start..end]) {
            let ly = y + (line_idx as i32) * 9;
            draw_text(buf, x, ly, slice, color);
        }
        start = end;
        line_idx += 1;
    }
    line_idx
}
