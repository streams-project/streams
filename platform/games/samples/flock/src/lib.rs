//! Deterministic no_std sheep-herding game for version 1 of the Wasm game ABI.

#![no_std]

use core::panic::PanicInfo;

const WIDTH: i32 = 320;
const HEIGHT: i32 = 180;
const PIXELS: usize = (WIDTH as usize) * (HEIGHT as usize);

const BUTTON_UP: i32 = 1;
const BUTTON_DOWN: i32 = 2;
const BUTTON_LEFT: i32 = 4;
const BUTTON_RIGHT: i32 = 8;
const BUTTON_OK: i32 = 16;

const FP_SHIFT: i32 = 8;
const FP: i32 = 1 << FP_SHIFT;

const HUD_H: i32 = 22;
const FIELD_LEFT: i32 = 8;
const FIELD_TOP: i32 = 28;
const FIELD_RIGHT: i32 = 312;
const FIELD_BOTTOM: i32 = 172;

const PEN_LEFT: i32 = 232;
const PEN_TOP: i32 = 44;
const PEN_RIGHT: i32 = 306;
const PEN_BOTTOM: i32 = 156;
const GATE_TOP: i32 = 72;
const GATE_BOTTOM: i32 = 128;
const PEN_CENTER_X: i32 = (PEN_LEFT + PEN_RIGHT) / 2;
const PEN_CENTER_Y: i32 = (PEN_TOP + PEN_BOTTOM) / 2;

const NUM_SHEEP: usize = 12;
const SHEEP_RADIUS: i32 = 4;
const DOG_RADIUS: i32 = 5;
const DOG_SPEED: i32 = 3 * FP;
const DOG_DIAG_SPEED: i32 = 540;
const MAX_SHEEP_VEL: i32 = 5 * FP;

const BARK_DURATION: u16 = 14;
const BARK_COOLDOWN: u16 = 16;
const BARK_RADIUS: i32 = 64;
const WIND_PERIOD: u16 = 150;

const HUD_BG: u32 = u32::from_le_bytes([0x0D, 0x11, 0x17, 0xFF]);
const HUD_DIVIDER: u32 = u32::from_le_bytes([0x30, 0x36, 0x3D, 0xFF]);
const GRASS_BG: u32 = u32::from_le_bytes([0x12, 0x25, 0x1A, 0xFF]);
const GRASS_TUFT: u32 = u32::from_le_bytes([0x1A, 0x36, 0x26, 0xFF]);
const FIELD_BORDER: u32 = u32::from_le_bytes([0x3B, 0x52, 0x43, 0xFF]);
const PEN_FLOOR: u32 = u32::from_le_bytes([0x1A, 0x3D, 0x29, 0xFF]);
const PEN_FLOOR_FLASH: u32 = u32::from_le_bytes([0x28, 0x5B, 0x3C, 0xFF]);
const FENCE_COLOR: u32 = u32::from_le_bytes([0xD2, 0x99, 0x22, 0xFF]);
const FENCE_BRIGHT: u32 = u32::from_le_bytes([0xF2, 0xCC, 0x60, 0xFF]);
const WIND_STREAK: u32 = u32::from_le_bytes([0x2E, 0x5B, 0x48, 0xFF]);
const GATE_CHEVRON: u32 = u32::from_le_bytes([0x56, 0xD3, 0x64, 0xFF]);

const OUTLINE_COLOR: u32 = u32::from_le_bytes([0x0D, 0x11, 0x17, 0xFF]);
const SHEEP_WOOL: u32 = u32::from_le_bytes([0xF0, 0xF6, 0xFC, 0xFF]);
const SHEEP_PENNED: u32 = u32::from_le_bytes([0x8B, 0xF5, 0xA8, 0xFF]);
const SHEEP_FACE: u32 = u32::from_le_bytes([0x21, 0x26, 0x2D, 0xFF]);
const DOG_COAT: u32 = u32::from_le_bytes([0xFF, 0x8C, 0x42, 0xFF]);
const DOG_COLLAR: u32 = u32::from_le_bytes([0xFF, 0xFF, 0xFF, 0xFF]);
const BARK_OUTER: u32 = u32::from_le_bytes([0x58, 0xA6, 0xFF, 0xFF]);
const BARK_FADE: u32 = u32::from_le_bytes([0x38, 0x8B, 0xFD, 0xFF]);

const BAR_TRACK: u32 = u32::from_le_bytes([0x16, 0x1B, 0x22, 0xFF]);
const BAR_FILL: u32 = u32::from_le_bytes([0x3F, 0xB9, 0x50, 0xFF]);
const TEXT_WHITE: u32 = u32::from_le_bytes([0xF0, 0xF6, 0xFC, 0xFF]);
const TEXT_GOLD: u32 = u32::from_le_bytes([0xF2, 0xCC, 0x60, 0xFF]);
const WIND_ARROW: u32 = u32::from_le_bytes([0x58, 0xA6, 0xFF, 0xFF]);

// 4x6 pixel glyphs scaled 2x -> 8x12 pixels per digit (no sub-8px text).
const DIGIT_GLYPHS: [[u8; 6]; 10] = [
    [0b0110, 0b1001, 0b1001, 0b1001, 0b1001, 0b0110], // 0
    [0b0010, 0b0110, 0b0010, 0b0010, 0b0010, 0b0111], // 1
    [0b0110, 0b1001, 0b0010, 0b0100, 0b1000, 0b1111], // 2
    [0b1110, 0b0001, 0b0110, 0b0001, 0b0001, 0b1110], // 3
    [0b1001, 0b1001, 0b1111, 0b0001, 0b0001, 0b0001], // 4
    [0b1111, 0b1000, 0b1110, 0b0001, 0b0001, 0b1110], // 5
    [0b0111, 0b1000, 0b1110, 0b1001, 0b1001, 0b0110], // 6
    [0b1111, 0b0001, 0b0010, 0b0100, 0b0100, 0b0100], // 7
    [0b0110, 0b1001, 0b0110, 0b1001, 0b1001, 0b0110], // 8
    [0b0110, 0b1001, 0b0111, 0b0001, 0b0001, 0b1110], // 9
];

const FENCE_WALLS: [(i32, i32, i32, i32); 5] = [
    (PEN_LEFT, PEN_TOP, PEN_RIGHT, PEN_TOP + 3),
    (PEN_LEFT, PEN_BOTTOM - 3, PEN_RIGHT, PEN_BOTTOM),
    (PEN_RIGHT - 3, PEN_TOP, PEN_RIGHT, PEN_BOTTOM),
    (PEN_LEFT, PEN_TOP, PEN_LEFT + 3, GATE_TOP),
    (PEN_LEFT, GATE_BOTTOM, PEN_LEFT + 3, PEN_BOTTOM),
];

#[derive(Clone, Copy)]
struct Sheep {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    in_pen: bool,
    scored_wave: bool,
}

impl Sheep {
    const fn zero() -> Self {
        Self {
            x: 0,
            y: 0,
            vx: 0,
            vy: 0,
            in_pen: false,
            scored_wave: false,
        }
    }
}

struct RenderCache {
    sheep_px: [(i32, i32); NUM_SHEEP],
    dog_px: (i32, i32),
    wind_px: [(i32, i32); 5],
    bark: Option<(i32, i32, i32)>,
    score: u32,
    penned: u32,
    wind_dir: (i32, i32),
    flash: bool,
}

impl RenderCache {
    const fn new() -> Self {
        Self {
            sheep_px: [(0, 0); NUM_SHEEP],
            dog_px: (76, 100),
            wind_px: [(0, 0); 5],
            bark: None,
            score: u32::MAX,
            penned: u32::MAX,
            wind_dir: (i32::MAX, i32::MAX),
            flash: false,
        }
    }
}

struct State {
    rng: u64,
    prev_ms: i64,
    tick: u32,
    dog_x: i32,
    dog_y: i32,
    dog_dx: i32,
    dog_dy: i32,
    prev_buttons: i32,
    bark_timer: u16,
    bark_cooldown: u16,
    bark_x: i32,
    bark_y: i32,
    wind_x: i32,
    wind_y: i32,
    wind_timer: u16,
    wave: u32,
    score: u32,
    penned_count: u32,
    wave_flash: u16,
    sheep: [Sheep; NUM_SHEEP],
    cache: RenderCache,
}

impl State {
    const fn new() -> Self {
        Self {
            rng: 1,
            prev_ms: -1,
            tick: 0,
            dog_x: 76 * FP,
            dog_y: 100 * FP,
            dog_dx: 1,
            dog_dy: 0,
            prev_buttons: 0,
            bark_timer: 0,
            bark_cooldown: 0,
            bark_x: 76,
            bark_y: 100,
            wind_x: -18,
            wind_y: 8,
            wind_timer: WIND_PERIOD,
            wave: 1,
            score: 0,
            penned_count: 0,
            wave_flash: 0,
            sheep: [Sheep::zero(); NUM_SHEEP],
            cache: RenderCache::new(),
        }
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        if x == 0 {
            x = 0x9E37_79B9_7F4A_7C15;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    fn roll_wind(&mut self) {
        let r = self.next_rand();
        let boost = (self.wave.min(4) as i32) * 3;
        // Favor outward/crosswinds so unguarded sheep near the gate drift back out.
        const DIRS: [(i32, i32); 8] = [
            (-24, -6),
            (-22, 10),
            (-18, -18),
            (-16, 18),
            (-26, 0),
            (-6, -24),
            (-6, 24),
            (10, -14),
        ];
        let (bx, by) = DIRS[(r as usize) & 7];
        self.wind_x = bx + if bx < 0 { -boost } else { boost / 2 };
        self.wind_y = by + if by < 0 { -boost / 2 } else { boost / 2 };
        self.wind_timer = WIND_PERIOD;
    }

    fn spawn_flock(&mut self) {
        for i in 0..NUM_SHEEP {
            let rx = self.next_rand();
            let ry = self.next_rand();
            // Place first two sheep near the dog's starting corridor so early barks or nudges act immediately.
            let (px, py) = if i < 2 {
                let ox = ((rx % 44) as i32) + 84;
                let oy = ((ry % 48) as i32) + 76;
                (ox, oy)
            } else {
                let ox = ((rx % 172) as i32) + 28;
                let oy = ((ry % 124) as i32) + 38;
                (ox, oy)
            };
            self.sheep[i] = Sheep {
                x: px * FP,
                y: py * FP,
                vx: 0,
                vy: 0,
                in_pen: false,
                scored_wave: false,
            };
        }
        self.penned_count = 0;
    }
}

static mut SCREEN: [u32; PIXELS] = [0; PIXELS];
static mut BG_SCREEN: [u32; PIXELS] = [0; PIXELS];
static mut STATE: State = State::new();

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

fn isqrt(n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let mut val = n as u32;
    let mut res = 0u32;
    let mut bit = 1u32 << 30;
    while bit > val {
        bit >>= 2;
    }
    while bit != 0 {
        if val >= res + bit {
            val -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res as i32
}

fn step_simulation(state: &mut State, buttons: i32) {
    state.tick = state.tick.wrapping_add(1);
    if state.wave_flash > 0 {
        state.wave_flash -= 1;
    }
    if state.bark_timer > 0 {
        state.bark_timer -= 1;
    }
    if state.bark_cooldown > 0 {
        state.bark_cooldown -= 1;
    }

    if state.wind_timer <= 1 {
        state.roll_wind();
    } else {
        state.wind_timer -= 1;
    }

    let mut move_x = 0;
    let mut move_y = 0;
    if (buttons & BUTTON_LEFT) != 0 {
        move_x -= 1;
    }
    if (buttons & BUTTON_RIGHT) != 0 {
        move_x += 1;
    }
    if (buttons & BUTTON_UP) != 0 {
        move_y -= 1;
    }
    if (buttons & BUTTON_DOWN) != 0 {
        move_y += 1;
    }
    if move_x != 0 || move_y != 0 {
        let speed = if move_x != 0 && move_y != 0 {
            DOG_DIAG_SPEED
        } else {
            DOG_SPEED
        };
        state.dog_x = (state.dog_x + move_x * speed).clamp(
            (FIELD_LEFT + DOG_RADIUS) * FP,
            (FIELD_RIGHT - DOG_RADIUS) * FP,
        );
        state.dog_y = (state.dog_y + move_y * speed).clamp(
            (FIELD_TOP + DOG_RADIUS) * FP,
            (FIELD_BOTTOM - DOG_RADIUS) * FP,
        );
        state.dog_dx = move_x;
        state.dog_dy = move_y;
    }

    let ok_down = (buttons & BUTTON_OK) != 0;
    let ok_pressed = ok_down && (state.prev_buttons & BUTTON_OK) == 0;
    let bark_triggered = ok_pressed || (ok_down && state.bark_cooldown == 0);
    state.prev_buttons = buttons;

    let dog_px = state.dog_x >> FP_SHIFT;
    let dog_py = state.dog_y >> FP_SHIFT;

    if bark_triggered {
        state.bark_timer = BARK_DURATION;
        state.bark_cooldown = BARK_COOLDOWN;
        state.bark_x = dog_px;
        state.bark_y = dog_py;
    }

    // Snapshot positions before pairwise forces so updates are order-independent.
    let mut snap_x = [0i32; NUM_SHEEP];
    let mut snap_y = [0i32; NUM_SHEEP];
    for i in 0..NUM_SHEEP {
        snap_x[i] = state.sheep[i].x;
        snap_y[i] = state.sheep[i].y;
    }

    let mut penned = 0u32;
    let mut all_in = true;

    for i in 0..NUM_SHEEP {
        let sx = snap_x[i];
        let sy = snap_y[i];
        let spx = sx >> FP_SHIFT;
        let spy = sy >> FP_SHIFT;

        let mut fx = 0i32;
        let mut fy = 0i32;

        // 1. Shifting wind / drift (slightly sheltered deep inside the pen).
        let deep_in_pen =
            spx > PEN_LEFT + 16 && spx < PEN_RIGHT - 6 && spy > PEN_TOP + 6 && spy < PEN_BOTTOM - 6;
        if deep_in_pen {
            fx += state.wind_x / 2;
            fy += state.wind_y / 2;
        } else {
            fx += state.wind_x;
            fy += state.wind_y;
        }

        // 2. Flocking separation and mild cohesion.
        let mut coh_x = 0i32;
        let mut coh_y = 0i32;
        let mut coh_n = 0i32;
        for j in 0..NUM_SHEEP {
            if i == j {
                continue;
            }
            let dx = (sx - snap_x[j]) >> FP_SHIFT;
            let dy = (sy - snap_y[j]) >> FP_SHIFT;
            let d2 = dx * dx + dy * dy;
            if d2 < 169 {
                let d = isqrt(d2).max(1);
                let push = (14 - d) * 14;
                fx += (dx * push) / d;
                fy += (dy * push) / d;
            } else if d2 < 1764 {
                coh_x -= dx;
                coh_y -= dy;
                coh_n += 1;
            }
        }
        if coh_n > 0 {
            fx += (coh_x / coh_n).clamp(-4, 4);
            fy += (coh_y / coh_n).clamp(-4, 4);
        }

        // 3. Gentle proximity herding pressure from the sheepdog.
        let ddx = spx - dog_px;
        let ddy = spy - dog_py;
        let dd2 = ddx * ddx + ddy * ddy;
        if dd2 < 961 {
            let d = isqrt(dd2).max(1);
            let push = (32 - d) * 10;
            fx += (ddx * push) / d;
            fy += (ddy * push) / d;
        }

        // 4. Bark pulse impulse: strong scatter/nudge away from dog with herding bias toward pen.
        if bark_triggered && dd2 <= BARK_RADIUS * BARK_RADIUS {
            let d = isqrt(dd2).max(1);
            let kick = (BARK_RADIUS + 8 - d).max(18) * 16;
            fx += (ddx * kick) / d;
            fy += (ddy * kick) / d;

            let ptx = PEN_CENTER_X - spx;
            let pty = PEN_CENTER_Y - spy;
            let pd = isqrt(ptx * ptx + pty * pty).max(1);
            fx += (ptx * 160) / pd;
            fy += (pty * 160) / pd;
        }

        // 5. Periodic small wander jitter.
        if (state.tick.wrapping_add(i as u32) & 7) == 0 {
            let j = state.next_rand();
            fx += ((j & 15) as i32) - 8;
            fy += (((j >> 4) & 15) as i32) - 8;
        }

        let sheep = &mut state.sheep[i];
        sheep.vx = ((sheep.vx * 7) / 8 + fx).clamp(-MAX_SHEEP_VEL, MAX_SHEEP_VEL);
        sheep.vy = ((sheep.vy * 7) / 8 + fy).clamp(-MAX_SHEEP_VEL, MAX_SHEEP_VEL);

        let mut nx = sheep.x + sheep.vx;
        let mut ny = sheep.y + sheep.vy;

        // Outer pasture boundaries.
        let min_x = (FIELD_LEFT + SHEEP_RADIUS) * FP;
        let max_x = (FIELD_RIGHT - SHEEP_RADIUS) * FP;
        let min_y = (FIELD_TOP + SHEEP_RADIUS) * FP;
        let max_y = (FIELD_BOTTOM - SHEEP_RADIUS) * FP;
        if nx < min_x {
            nx = min_x;
            sheep.vx = -(sheep.vx >> 1);
        } else if nx > max_x {
            nx = max_x;
            sheep.vx = -(sheep.vx >> 1);
        }
        if ny < min_y {
            ny = min_y;
            sheep.vy = -(sheep.vy >> 1);
        } else if ny > max_y {
            ny = max_y;
            sheep.vy = -(sheep.vy >> 1);
        }

        // Resolve collisions against the 5 pen wall segments.
        let r_fp = SHEEP_RADIUS * FP;
        for &(wx0, wy0, wx1, wy1) in &FENCE_WALLS {
            let ex0 = wx0 * FP - r_fp;
            let ey0 = wy0 * FP - r_fp;
            let ex1 = wx1 * FP + r_fp;
            let ey1 = wy1 * FP + r_fp;
            if nx > ex0 && nx < ex1 && ny > ey0 && ny < ey1 {
                let dl = nx - ex0;
                let dr = ex1 - nx;
                let dt = ny - ey0;
                let db = ey1 - ny;
                let min_x_pen = dl.min(dr);
                let min_y_pen = dt.min(db);
                if min_x_pen < min_y_pen {
                    if dl < dr {
                        nx = ex0;
                    } else {
                        nx = ex1;
                    }
                    sheep.vx = -(sheep.vx >> 1);
                } else {
                    if dt < db {
                        ny = ey0;
                    } else {
                        ny = ey1;
                    }
                    sheep.vy = -(sheep.vy >> 1);
                }
            }
        }

        sheep.x = nx;
        sheep.y = ny;

        let cx = nx >> FP_SHIFT;
        let cy = ny >> FP_SHIFT;
        let now_in_pen = if sheep.in_pen {
            (PEN_LEFT + 4..=PEN_RIGHT - 4).contains(&cx)
                && (PEN_TOP + 4..=PEN_BOTTOM - 4).contains(&cy)
        } else {
            (PEN_LEFT + 7..=PEN_RIGHT - 7).contains(&cx)
                && (PEN_TOP + 7..=PEN_BOTTOM - 7).contains(&cy)
        };
        if now_in_pen && !sheep.in_pen {
            if !sheep.scored_wave {
                state.score = state.score.saturating_add(25);
                sheep.scored_wave = true;
            } else {
                state.score = state.score.saturating_add(5);
            }
        }
        sheep.in_pen = now_in_pen;
        if now_in_pen {
            penned += 1;
        } else {
            all_in = false;
        }
    }

    state.penned_count = penned;
    if state.tick.is_multiple_of(30) && penned > 0 {
        state.score = state.score.saturating_add(penned);
    }
    if all_in {
        state.score = state.score.saturating_add(100 * state.wave);
        state.wave = state.wave.saturating_add(1);
        state.wave_flash = 24;
        state.roll_wind();
        state.spawn_flock();
    }
}

#[inline(always)]
fn set_pixel(buf: &mut [u32; PIXELS], x: i32, y: i32, color: u32) {
    if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
        buf[(y as usize) * (WIDTH as usize) + (x as usize)] = color;
    }
}

#[inline(always)]
fn restore_pixel(buf: &mut [u32; PIXELS], bg: &[u32; PIXELS], x: i32, y: i32) {
    if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
        let idx = (y as usize) * (WIDTH as usize) + (x as usize);
        buf[idx] = bg[idx];
    }
}

fn fill_rect(buf: &mut [u32; PIXELS], x0: i32, y0: i32, w: i32, h: i32, color: u32) {
    let sx = x0.clamp(0, WIDTH) as usize;
    let ex = (x0 + w).clamp(0, WIDTH) as usize;
    let sy = y0.clamp(0, HEIGHT) as usize;
    let ey = (y0 + h).clamp(0, HEIGHT) as usize;
    let stride = WIDTH as usize;
    for y in sy..ey {
        let row = y * stride;
        buf[row + sx..row + ex].fill(color);
    }
}

fn restore_rect(buf: &mut [u32; PIXELS], bg: &[u32; PIXELS], x0: i32, y0: i32, w: i32, h: i32) {
    let sx = x0.clamp(0, WIDTH) as usize;
    let ex = (x0 + w).clamp(0, WIDTH) as usize;
    let sy = y0.clamp(0, HEIGHT) as usize;
    let ey = (y0 + h).clamp(0, HEIGHT) as usize;
    let stride = WIDTH as usize;
    for y in sy..ey {
        let row = y * stride;
        buf[row + sx..row + ex].copy_from_slice(&bg[row + sx..row + ex]);
    }
}

fn plot_circle_ring(cx: i32, cy: i32, radius: i32, mut plot: impl FnMut(i32, i32)) {
    if radius <= 1 {
        return;
    }
    let mut x = radius;
    let mut y = 0;
    let mut err = 1 - radius;
    while x >= y {
        plot(cx + x, cy + y);
        plot(cx + y, cy + x);
        plot(cx - y, cy + x);
        plot(cx - x, cy + y);
        plot(cx - x, cy - y);
        plot(cx - y, cy - x);
        plot(cx + y, cy - x);
        plot(cx + x, cy - y);
        y += 1;
        if err < 0 {
            err += 2 * y + 1;
        } else {
            x -= 1;
            err += 2 * (y - x) + 1;
        }
    }
}

fn draw_circle_ring(buf: &mut [u32; PIXELS], cx: i32, cy: i32, radius: i32, color: u32) {
    plot_circle_ring(cx, cy, radius, |px, py| {
        if py >= HUD_H + 2 {
            set_pixel(buf, px, py, color);
        }
    });
}

fn restore_circle_ring(buf: &mut [u32; PIXELS], bg: &[u32; PIXELS], cx: i32, cy: i32, radius: i32) {
    plot_circle_ring(cx, cy, radius, |px, py| {
        if py >= HUD_H + 2 {
            restore_pixel(buf, bg, px, py);
        }
    });
}

fn draw_digit_8x12(buf: &mut [u32; PIXELS], x0: i32, y0: i32, digit: u32, color: u32) {
    let glyph = DIGIT_GLYPHS[(digit % 10) as usize];
    for (row_idx, &bits) in glyph.iter().enumerate() {
        let y = y0 + (row_idx as i32) * 2;
        for col_idx in 0..4 {
            if (bits & (1 << (3 - col_idx))) != 0 {
                fill_rect(buf, x0 + col_idx * 2, y, 2, 2, color);
            }
        }
    }
}

fn draw_number_5(buf: &mut [u32; PIXELS], x0: i32, y0: i32, mut val: u32, color: u32) {
    let mut digits = [0u32; 5];
    for slot in digits.iter_mut().rev() {
        *slot = val % 10;
        val /= 10;
    }
    for (i, &d) in digits.iter().enumerate() {
        draw_digit_8x12(buf, x0 + (i as i32) * 10, y0, d, color);
    }
}

fn draw_number_2(buf: &mut [u32; PIXELS], x0: i32, y0: i32, val: u32, color: u32) {
    let clamped = val.min(99);
    draw_digit_8x12(buf, x0, y0, clamped / 10, color);
    draw_digit_8x12(buf, x0 + 10, y0, clamped % 10, color);
}

fn draw_sheep(buf: &mut [u32; PIXELS], sheep: &Sheep) {
    let cx = sheep.x >> FP_SHIFT;
    let cy = sheep.y >> FP_SHIFT;
    let wool = if sheep.in_pen {
        SHEEP_PENNED
    } else {
        SHEEP_WOOL
    };

    // 8x8 high-contrast sheep sprite with dark outline and directional head dot.
    fill_rect(buf, cx - 3, cy - 4, 6, 8, OUTLINE_COLOR);
    fill_rect(buf, cx - 4, cy - 3, 8, 6, OUTLINE_COLOR);
    fill_rect(buf, cx - 2, cy - 3, 4, 6, wool);
    fill_rect(buf, cx - 3, cy - 2, 6, 4, wool);

    let hx = if sheep.vx > 32 {
        cx + 1
    } else if sheep.vx < -32 {
        cx - 3
    } else {
        cx - 1
    };
    let hy = if sheep.vy > 32 {
        cy + 1
    } else if sheep.vy < -32 {
        cy - 2
    } else {
        cy - 1
    };
    fill_rect(buf, hx, hy, 2, 2, SHEEP_FACE);
}

fn draw_dog(buf: &mut [u32; PIXELS], state: &State) {
    let cx = state.dog_x >> FP_SHIFT;
    let cy = state.dog_y >> FP_SHIFT;

    // 10x10 high-contrast amber sheepdog with dark outline and white collar/muzzle.
    fill_rect(buf, cx - 4, cy - 5, 8, 10, OUTLINE_COLOR);
    fill_rect(buf, cx - 5, cy - 4, 10, 8, OUTLINE_COLOR);
    fill_rect(buf, cx - 3, cy - 4, 6, 8, DOG_COAT);
    fill_rect(buf, cx - 4, cy - 3, 8, 6, DOG_COAT);

    // White collar mark in center.
    fill_rect(buf, cx - 1, cy - 1, 2, 2, DOG_COLLAR);
    // Directional nose indicator.
    let nx = cx + state.dog_dx * 3;
    let ny = cy + state.dog_dy * 3;
    fill_rect(buf, nx - 1, ny - 1, 2, 2, OUTLINE_COLOR);
}

fn draw_wind_arrow(buf: &mut [u32; PIXELS], x0: i32, y0: i32, wx: i32, wy: i32) {
    // 16x14 HUD compass box with a 10x10 directional arrow.
    fill_rect(buf, x0, y0, 18, 16, BAR_TRACK);
    fill_rect(buf, x0 + 1, y0 + 1, 16, 14, HUD_BG);

    let cx = x0 + 9;
    let cy = y0 + 8;
    let sx = if wx > 6 {
        1
    } else if wx < -6 {
        -1
    } else {
        0
    };
    let sy = if wy > 6 {
        1
    } else if wy < -6 {
        -1
    } else {
        0
    };

    // Draw shaft from center toward direction and arrowhead tip.
    for step in -3..=4 {
        let px = cx + sx * step;
        let py = cy + sy * step;
        fill_rect(buf, px - 1, py - 1, 2, 2, WIND_ARROW);
    }
    let tip_x = cx + sx * 4;
    let tip_y = cy + sy * 4;
    fill_rect(buf, tip_x - 1, tip_y - 1, 3, 3, TEXT_WHITE);
}

fn render_static_bg(bg: &mut [u32; PIXELS], flash: bool) {
    bg[0..((HUD_H as usize) * (WIDTH as usize))].fill(HUD_BG);
    bg[((HUD_H as usize) * (WIDTH as usize))..(((HUD_H + 2) as usize) * (WIDTH as usize))]
        .fill(HUD_DIVIDER);
    bg[(((HUD_H + 2) as usize) * (WIDTH as usize))..PIXELS].fill(GRASS_BG);

    // Subtle pasture tufts for ground reference.
    let mut ty = 36;
    while ty < FIELD_BOTTOM - 4 {
        let mut tx = 18;
        while tx < PEN_LEFT - 10 {
            fill_rect(bg, tx, ty, 2, 2, GRASS_TUFT);
            tx += 28;
        }
        ty += 24;
    }

    // Safe pen interior floor.
    let pen_floor = if flash { PEN_FLOOR_FLASH } else { PEN_FLOOR };
    fill_rect(
        bg,
        PEN_LEFT + 3,
        PEN_TOP + 3,
        PEN_RIGHT - PEN_LEFT - 6,
        PEN_BOTTOM - PEN_TOP - 6,
        pen_floor,
    );

    // Gate arrow chevrons guiding into the pen opening.
    for &cy in &[84, 112] {
        fill_rect(bg, PEN_LEFT - 14, cy - 3, 2, 2, GATE_CHEVRON);
        fill_rect(bg, PEN_LEFT - 12, cy - 1, 2, 2, GATE_CHEVRON);
        fill_rect(bg, PEN_LEFT - 14, cy + 1, 2, 2, GATE_CHEVRON);
    }

    // Outer boundary frame.
    fill_rect(bg, 4, 24, WIDTH - 8, 2, FIELD_BORDER);
    fill_rect(bg, 4, HEIGHT - 6, WIDTH - 8, 2, FIELD_BORDER);
    fill_rect(bg, 4, 24, 2, HEIGHT - 30, FIELD_BORDER);
    fill_rect(bg, WIDTH - 6, 24, 2, HEIGHT - 30, FIELD_BORDER);

    // Pen fence walls and high-contrast gate posts.
    let fence_color = if flash { FENCE_BRIGHT } else { FENCE_COLOR };
    for &(x0, y0, x1, y1) in &FENCE_WALLS {
        fill_rect(bg, x0, y0, x1 - x0, y1 - y0, fence_color);
    }
    fill_rect(bg, PEN_LEFT - 1, GATE_TOP - 4, 5, 4, FENCE_BRIGHT);
    fill_rect(bg, PEN_LEFT - 1, GATE_BOTTOM, 5, 4, FENCE_BRIGHT);

    // Static HUD badges and bar frame.
    fill_rect(bg, 10, 8, 6, 6, TEXT_GOLD);
    fill_rect(bg, 12, 6, 2, 10, TEXT_GOLD);
    fill_rect(bg, 8, 10, 10, 2, TEXT_GOLD);

    fill_rect(bg, 84, 5, 150, 12, HUD_DIVIDER);
    fill_rect(bg, 86, 7, 146, 8, BAR_TRACK);

    fill_rect(bg, 268, 7, 8, 8, SHEEP_WOOL);
    fill_rect(bg, 272, 10, 2, 2, SHEEP_FACE);
}

fn draw_hud_dynamic(buf: &mut [u32; PIXELS], bg: &[u32; PIXELS], state: &mut State, force: bool) {
    if force || state.score != state.cache.score {
        restore_rect(buf, bg, 22, 5, 48, 12);
        draw_number_5(buf, 22, 5, state.score, TEXT_WHITE);
        state.cache.score = state.score;
    }

    if force || state.penned_count != state.cache.penned {
        let bar_x = 84;
        let bar_y = 5;
        let bar_h = 12;
        let seg_w = 10;
        let seg_gap = 2;
        for i in 0..(NUM_SHEEP as i32) {
            let sx = bar_x + 4 + i * (seg_w + seg_gap);
            let color = if (i as u32) < state.penned_count {
                BAR_FILL
            } else {
                HUD_DIVIDER
            };
            fill_rect(buf, sx, bar_y + 3, seg_w, bar_h - 6, color);
        }
        restore_rect(buf, bg, 244, 5, 18, 12);
        draw_number_2(buf, 244, 5, state.penned_count, GATE_CHEVRON);
        state.cache.penned = state.penned_count;
    }

    let wind_dir = (state.wind_x, state.wind_y);
    if force || wind_dir != state.cache.wind_dir {
        draw_wind_arrow(buf, 292, 3, state.wind_x, state.wind_y);
        state.cache.wind_dir = wind_dir;
    }
}

fn render(buf: &mut [u32; PIXELS], bg: &mut [u32; PIXELS], state: &mut State, full_redraw: bool) {
    let flash = state.wave_flash > 0;
    let rebuild_bg = full_redraw || flash != state.cache.flash;
    if rebuild_bg {
        render_static_bg(bg, flash);
        buf.copy_from_slice(bg);
        state.cache.flash = flash;
    } else {
        for &(wx, wy) in &state.cache.wind_px {
            restore_rect(buf, bg, wx, wy, 6, 2);
        }
        if let Some((bx, by, radius)) = state.cache.bark {
            restore_circle_ring(buf, bg, bx, by, radius);
            restore_circle_ring(buf, bg, bx, by, radius - 1);
        }
        for &(sx, sy) in &state.cache.sheep_px {
            restore_rect(buf, bg, sx - 4, sy - 4, 8, 8);
        }
        let (dx, dy) = state.cache.dog_px;
        restore_rect(buf, bg, dx - 5, dy - 5, 10, 10);
    }

    draw_hud_dynamic(buf, bg, state, rebuild_bg);

    // Drifting wind streaks across the field.
    for s in 0..5usize {
        let si = s as i32;
        let phase_x = ((state.tick as i32) * (state.wind_x / 4)) + si * 61;
        let phase_y = ((state.tick as i32) * (state.wind_y / 4)) + si * 37;
        let sx = 16 + phase_x.rem_euclid(PEN_LEFT - 28);
        let sy = 32 + phase_y.rem_euclid(FIELD_BOTTOM - 40);
        fill_rect(buf, sx, sy, 6, 2, WIND_STREAK);
        state.cache.wind_px[s] = (sx, sy);
    }

    // Expanding bark pulse ring.
    if state.bark_timer > 0 {
        let elapsed = (BARK_DURATION - state.bark_timer) as i32;
        let radius = 8 + elapsed * 4;
        let color = if state.bark_timer > 5 {
            BARK_OUTER
        } else {
            BARK_FADE
        };
        draw_circle_ring(buf, state.bark_x, state.bark_y, radius, color);
        draw_circle_ring(buf, state.bark_x, state.bark_y, radius - 1, color);
        state.cache.bark = Some((state.bark_x, state.bark_y, radius));
    } else {
        state.cache.bark = None;
    }

    // Flock dots (sheep) and sheepdog cursor.
    for i in 0..NUM_SHEEP {
        draw_sheep(buf, &state.sheep[i]);
        state.cache.sheep_px[i] = (state.sheep[i].x >> FP_SHIFT, state.sheep[i].y >> FP_SHIFT);
    }
    draw_dog(buf, state);
    state.cache.dog_px = (state.dog_x >> FP_SHIFT, state.dog_y >> FP_SHIFT);
}

#[unsafe(no_mangle)]
pub extern "C" fn game_abi() -> i32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn game_init(seed: i64) {
    let mut mixed = (seed as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^= mixed >> 31;
    if mixed == 0 {
        mixed = 1;
    }

    let state_ptr = &raw mut STATE;
    let state = unsafe { &mut *state_ptr };
    *state = State::new();
    state.rng = mixed;
    state.roll_wind();
    state.spawn_flock();

    let buf_ptr = &raw mut SCREEN;
    let buf = unsafe { &mut *buf_ptr };
    let bg_ptr = &raw mut BG_SCREEN;
    let bg = unsafe { &mut *bg_ptr };
    render(buf, bg, state, true);
}

#[unsafe(no_mangle)]
pub extern "C" fn game_frame(now_ms: i64, buttons: i32) {
    let state_ptr = &raw mut STATE;
    let state = unsafe { &mut *state_ptr };
    let steps = if state.prev_ms >= 0 && now_ms > state.prev_ms && (now_ms - state.prev_ms) > 24 {
        2
    } else {
        1
    };
    state.prev_ms = now_ms;

    for s in 0..steps {
        let step_buttons = if s == 0 {
            buttons
        } else {
            buttons & !BUTTON_OK
        };
        step_simulation(state, step_buttons);
    }

    let buf_ptr = &raw mut SCREEN;
    let buf = unsafe { &mut *buf_ptr };
    let bg_ptr = &raw mut BG_SCREEN;
    let bg = unsafe { &mut *bg_ptr };
    render(buf, bg, state, false);
}

#[unsafe(no_mangle)]
pub extern "C" fn game_screen() -> i32 {
    (&raw const SCREEN) as *const u8 as i32
}
