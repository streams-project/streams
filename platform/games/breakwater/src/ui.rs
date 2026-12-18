#![forbid(unsafe_code)]

//! Title, Main Menu, Options, Pause Map (with Zoom), Logs, Polaroids, Achievements, Epilogue & Loop UI.

use crate::font::{
    FrameBuf, draw_double_focus_rings, draw_dry_brush_swath, draw_line, draw_spinner, draw_text,
    draw_text_centered, draw_text_wrapped, fill_pill, fill_rect, fill_rect_alpha, put_px,
    put_px_alpha, rgb, stroke_pill, stroke_rect, text_width,
};
use crate::story::{ACHIEVEMENTS, FIELD_LOGS, OBJECTIVES, PHOTOS, ending_summary};
use crate::textures::{TEX_ISLAND_MAP, blit_texture};
use crate::types::{
    GameState, HEIGHT, NUM_ACHIEVEMENTS, NUM_ANOMALIES, NUM_LOGS, NUM_PHOTOS, PhotoArt, WIDTH,
};
use crate::world::LOCATION_THEMES;

pub fn draw_saving_banner(buf: &FrameBuf, tick: u32) {
    fill_pill(buf, 8, HEIGHT - 18, 72, 13, rgb(0x04, 0x05, 0x06), 220);
    draw_spinner(buf, 17, HEIGHT - 12, 6, tick, rgb(0xE8, 0xE8, 0xE6));
    draw_text(buf, 26, HEIGHT - 14, "SAVING...", rgb(0xE8, 0xE8, 0xE6));
}

pub fn draw_title(buf: &FrameBuf, state: &GameState) {
    // Soft feathered vertical scrim behind BREAKWATER so ZERO harsh horizontal seam crosses Foghorn Plaza
    fill_rect_alpha(buf, 0, 44, WIDTH, 10, rgb(0x07, 0x0C, 0x0F), 32);
    fill_rect_alpha(buf, 0, 54, WIDTH, 12, rgb(0x07, 0x0C, 0x0F), 68);
    fill_rect_alpha(buf, 0, 66, WIDTH, 44, rgb(0x07, 0x0C, 0x0F), 102);
    fill_rect_alpha(buf, 0, 110, WIDTH, 16, rgb(0x07, 0x0C, 0x0F), 68);
    fill_rect_alpha(buf, 0, 126, WIDTH, 16, rgb(0x07, 0x0C, 0x0F), 32);

    // Centered BREAKWATER wordmark (5x7 scale 3 -> 10*18-3 = 177px wide)
    let title = "BREAKWATER";
    let ty = 60;
    // Bisecting oscillating radio-wave line behind/across wordmark
    let mid_y = ty + 10;
    for x in 42..278 {
        let wave = if ((x + state.tick as i32) & 15) == 0 {
            1
        } else if ((x + state.tick as i32) & 31) == 8 {
            -1
        } else {
            0
        };
        put_px_alpha(buf, x, mid_y + wave, rgb(0x3E, 0xC6, 0xD8), 215);
    }
    draw_text_centered(buf, WIDTH / 2, ty, title, rgb(0xFF, 0xFF, 0xFF), 3, 255);

    draw_text_centered(
        buf,
        WIDTH / 2,
        ty + 27,
        "SIGNAL AT BREAKWATER POINT",
        rgb(0xEC, 0xEC, 0xE7),
        1,
        230,
    );

    if state.loop_count >= 1 {
        draw_text_centered(
            buf,
            WIDTH / 2,
            ty + 38,
            "TIMELINE LOOP ACTIVE",
            rgb(0xE2, 0xB4, 0x48),
            1,
            235,
        );
    }

    // START CTA with concentric double-ring animated circular focus halo
    let sy = 128;
    draw_double_focus_rings(
        buf,
        WIDTH / 2,
        sy + 3,
        19,
        state.tick,
        rgb(0xFF, 0xFF, 0xFF),
    );
    draw_text_centered(buf, WIDTH / 2, sy, "START", rgb(0xFF, 0xFF, 0xFF), 1, 255);

    if state.saving_ticks > 0 {
        draw_saving_banner(buf, state.tick);
    }
}

pub fn draw_main_menu(buf: &FrameBuf, state: &GameState) {
    let items: [&str; 3] = [
        if state.has_save_progress {
            "CONTINUE"
        } else {
            "NEW STORY"
        },
        if state.has_save_progress {
            "NEW LOOP"
        } else {
            "OPTIONS"
        },
        "OPTIONS",
    ];
    let count = if state.has_save_progress { 3 } else { 2 };

    let rx = 216;
    let ry = 104;
    for (i, label) in items.iter().take(count).enumerate() {
        let iy = ry + (i as i32) * 18;
        let selected = state.menu_idx as usize == i;
        if selected {
            draw_dry_brush_swath(buf, rx - 4, iy - 3, 86, 13, state.tick);
            draw_text(buf, rx + 4, iy, label, rgb(0x28, 0x33, 0x20));
        } else {
            draw_text(buf, rx + 4, iy, label, rgb(0xE8, 0xE8, 0xE6));
        }
    }

    draw_text(buf, 248, HEIGHT - 12, "v. 1.0.0", rgb(0x8C, 0x92, 0x8B));
    if state.saving_ticks > 0 {
        draw_saving_banner(buf, state.tick);
    }
}

pub fn draw_options(buf: &FrameBuf, state: &GameState) {
    fill_rect_alpha(buf, 0, 0, WIDTH, HEIGHT, rgb(0x06, 0x0A, 0x0C), 165);

    let px = 166;
    let py = 20;
    let pw = 142;
    let ph = 140;
    fill_rect_alpha(buf, px, py, pw, ph, rgb(0x10, 0x16, 0x18), 225);
    stroke_rect(buf, px, py, pw, ph, rgb(0x41, 0x4A, 0x45));

    draw_text(buf, px + 10, py + 8, "OPTIONS", rgb(0xFF, 0xFF, 0xFF));

    let rows = ["SUBTITLES", "MUSIC VOL", "SFX VOL", "VO VOL", "BACK"];
    for (i, label) in rows.iter().enumerate() {
        let ry = py + 28 + (i as i32) * 20;
        let selected = state.menu_idx as usize == i;
        if selected {
            draw_dry_brush_swath(buf, px + 6, ry - 3, 70, 12, state.tick);
            draw_text(buf, px + 10, ry, label, rgb(0x24, 0x2E, 0x1C));
        } else {
            draw_text(buf, px + 10, ry, label, rgb(0xE8, 0xE8, 0xE6));
        }

        match i {
            0 => {
                // SUBTITLES checkbox + concentric focus ring on hover
                let bx = px + 114;
                let by = ry - 1;
                stroke_rect(buf, bx, by, 9, 9, rgb(0xFF, 0xFF, 0xFF));
                if state.opt_subtitles {
                    draw_line(buf, bx + 2, by + 4, bx + 4, by + 7, rgb(0xFF, 0xFF, 0xFF));
                    draw_line(buf, bx + 4, by + 7, bx + 7, by + 2, rgb(0xFF, 0xFF, 0xFF));
                }
                if selected {
                    draw_double_focus_rings(
                        buf,
                        bx + 4,
                        by + 4,
                        8,
                        state.tick,
                        rgb(0xFF, 0xFF, 0xFF),
                    );
                }
            }
            1..=3 => {
                let val = match i {
                    1 => state.opt_music,
                    2 => state.opt_sfx,
                    _ => state.opt_vo,
                };
                let sx = px + 84;
                let sw = 48;
                fill_rect(buf, sx, ry + 2, sw, 3, rgb(0x38, 0x42, 0x40));
                fill_rect(
                    buf,
                    sx,
                    ry + 2,
                    (val as i32 * sw) / 10,
                    3,
                    rgb(0xFF, 0xFF, 0xFF),
                );
            }
            _ => {}
        }
    }

    draw_text(
        buf,
        px + 84,
        py + ph - 12,
        "v. 1.0.0",
        rgb(0x8C, 0x92, 0x8B),
    );
}

pub fn draw_pause_map(buf: &FrameBuf, state: &GameState) {
    // Blit real painted Breakwater Point Island parchment behind map overlay
    blit_texture(TEX_ISLAND_MAP, buf);
    if !state.map_zoomed {
        // Dark translucent right sidebar backing for vertical menu
        fill_rect_alpha(buf, 224, 0, WIDTH - 224, HEIGHT, rgb(0x09, 0x0F, 0x12), 215);
    }
    let (mx, my, mw, mh) = if state.map_zoomed {
        (8, 8, 304, 164)
    } else {
        (8, 8, 212, 164)
    };
    stroke_rect(buf, mx, my, mw, mh, rgb(0xEC, 0xEC, 0xE7));

    // Header pill over parchment
    fill_pill(buf, mx + 6, my + 5, 134, 21, rgb(0x0D, 0x15, 0x18), 222);
    draw_text(
        buf,
        mx + 10,
        my + 7,
        "BREAKWATER POINT",
        rgb(0xEC, 0xEC, 0xE7),
    );
    draw_text(
        buf,
        mx + 10,
        my + 16,
        "STATION 102.3 MHZ",
        rgb(0xD4, 0xD2, 0x58),
    );

    let scale_x = |px: i32| mx + ((px - 20) * (mw - 20)) / 210;
    let scale_y = |py: i32| my + ((py - 18) * (mh - 42)) / 130 + 18;

    for idx in 0..7 {
        let (x0, y0) = LOCATION_THEMES[idx].map_xy;
        let (x1, y1) = LOCATION_THEMES[idx + 1].map_xy;
        draw_line(
            buf,
            scale_x(x0),
            scale_y(y0),
            scale_x(x1),
            scale_y(y1),
            rgb(0x28, 0x32, 0x30),
        );
    }

    for (i, theme) in LOCATION_THEMES.iter().enumerate() {
        let lx = scale_x(theme.map_xy.0);
        let ly = scale_y(theme.map_xy.1);
        let active_here = state.location as usize == i;
        let target_beacon = i == 5 || i == 6; // Signal Tower / Bunker Hall beacons
        if active_here {
            let halo = 5 + ((state.tick / 14) & 1) as i32;
            fill_pill(
                buf,
                lx - halo,
                ly - halo,
                halo * 2 + 1,
                halo * 2 + 1,
                rgb(0x60, 0xB0, 0x5B),
                238,
            );
            stroke_pill(
                buf,
                lx - halo,
                ly - halo,
                halo * 2 + 1,
                halo * 2 + 1,
                rgb(0xFF, 0xFF, 0xFF),
            );
        } else if target_beacon {
            fill_rect(buf, lx - 3, ly - 3, 6, 6, rgb(0xE2, 0xB4, 0x48));
            stroke_rect(buf, lx - 3, ly - 3, 6, 6, rgb(0x14, 0x21, 0x25));
        } else {
            fill_rect(buf, lx - 2, ly - 2, 5, 5, rgb(0x14, 0x21, 0x25));
        }
        if state.map_zoomed || active_here || i == 0 || i == 3 || i == 5 || i == 6 {
            let name = theme.id.short_name();
            let nw = text_width(name, 1) + 4;
            let px = (lx + 6).min(mx + mw - nw - 4);
            let py = if px < lx + 4 { ly + 6 } else { ly - 4 };
            fill_pill(buf, px, py, nw, 9, rgb(0x0B, 0x12, 0x15), 205);
            draw_text(buf, px + 2, py + 1, name, rgb(0xFF, 0xFF, 0xFF));
        }
    }

    // Objectives checklist bottom-left inside high-contrast dark scrim card
    fill_pill(
        buf,
        mx + 18,
        my + mh - 46,
        mw - 24,
        42,
        rgb(0x0A, 0x11, 0x15),
        228,
    );
    let oy_start = my + mh - 43;
    let mut row = 0i32;
    // Draw active objectives first so current goals always appear brightly, then completed ones
    for pass_done in [false, true] {
        for (i, label) in OBJECTIVES.iter().enumerate() {
            let done = (state.objectives_done & (1u16 << i)) != 0;
            let active = (state.objectives_active & (1u16 << i)) != 0;
            if pass_done != done || (!done && !active) {
                continue;
            }
            if row >= 3 {
                break;
            }
            let oy = oy_start + row * 9;
            let col = if done {
                rgb(0x9A, 0x9C, 0x95)
            } else {
                rgb(0xFF, 0x7A, 0x70)
            };
            draw_text(buf, mx + 22, oy, label, col);
            if done {
                let w = text_width(label, 1);
                draw_line(
                    buf,
                    mx + 22,
                    oy + 3,
                    mx + 22 + w,
                    oy + 3,
                    rgb(0xEC, 0xEC, 0xE7),
                );
            }
            row += 1;
        }
    }

    let anom_cnt = state.anomalies_mask.count_ones().min(NUM_ANOMALIES as u32);
    let mut abuf = [b' '; 15];
    abuf[..10].copy_from_slice(b"ANOMALIES ");
    abuf[10] = if anom_cnt >= 10 { b'1' } else { b' ' };
    abuf[11] = b'0' + (anom_cnt % 10) as u8;
    abuf[12] = b'/';
    abuf[13] = b'1';
    abuf[14] = b'2';
    if let Ok(astr) = core::str::from_utf8(&abuf) {
        draw_text(buf, mx + mw - 96, my + mh - 12, astr, rgb(0x3E, 0xC6, 0xD8));
    }

    let zx = mx + 6;
    let zy = my + mh - 14;
    fill_rect(buf, zx, zy, 10, 10, rgb(0xEC, 0xEC, 0xE7));
    stroke_rect(buf, zx, zy, 10, 10, rgb(0x14, 0x21, 0x25));
    draw_text(
        buf,
        zx + 3,
        zy + 2,
        if state.map_zoomed { "-" } else { "+" },
        rgb(0x14, 0x21, 0x25),
    );

    // Right vertical menu (`RESUME`, `LOGS`, `PHOTOS`, `TROPHIES`, `OPTIONS`, `MAIN MENU`) when unzoomed
    if !state.map_zoomed {
        let menu_items = [
            "RESUME",
            "LOGS",
            "PHOTOS",
            "TROPHIES",
            "OPTIONS",
            "MAIN MENU",
        ];
        let vx = 234;
        let vy = 28;
        for (i, label) in menu_items.iter().enumerate() {
            let iy = vy + (i as i32) * 20;
            let selected = state.menu_idx as usize == i;
            if selected {
                draw_dry_brush_swath(buf, vx - 4, iy - 3, 78, 12, state.tick);
                draw_text(buf, vx + 2, iy, label, rgb(0x30, 0x3A, 0x22));
            } else {
                draw_text(buf, vx + 2, iy, label, rgb(0xFF, 0xFF, 0xFF));
            }
        }
        draw_text(buf, vx + 2, HEIGHT - 14, "L/R:ZOOM", rgb(0x9C, 0xA6, 0xA4));
    } else {
        draw_text_centered(
            buf,
            WIDTH / 2,
            HEIGHT - 10,
            "L/R OR BACK: UNZOOM",
            rgb(0xEC, 0xEC, 0xE7),
            1,
            255,
        );
    }
}

pub fn draw_pause_logs(buf: &FrameBuf, state: &GameState) {
    fill_rect(buf, 0, 0, WIDTH, HEIGHT, rgb(0x09, 0x0E, 0x11));
    draw_text(
        buf,
        14,
        10,
        "CLARA VANCE FIELD LOGS (1947-1978)",
        rgb(0xE0, 0xDD, 0xD0),
    );

    let sel = (state.gallery_cursor as usize).min(NUM_LOGS - 1);
    let sel_unlocked = (state.logs_mask & (1u16 << sel)) != 0;
    let log = &FIELD_LOGS[sel];

    // Left large readable card preview
    let lx = 14;
    let ly = 26;
    fill_rect(buf, lx, ly, 152, 134, rgb(0xE0, 0xDD, 0xD0));
    stroke_rect(buf, lx, ly, 152, 134, rgb(0x8E, 0x8B, 0x82));
    if sel_unlocked {
        draw_text(buf, lx + 8, ly + 8, log.title, rgb(0x17, 0x23, 0x26));
        draw_text(buf, lx + 8, ly + 18, log.year, rgb(0x4E, 0x6A, 0x73));
        draw_text(
            buf,
            lx + 8,
            ly + 28,
            log.location.short_name(),
            rgb(0x6B, 0x74, 0x48),
        );
        draw_text_wrapped(
            buf,
            lx + 8,
            ly + 44,
            log.excerpt,
            22,
            8,
            rgb(0x17, 0x23, 0x26),
        );
    } else {
        draw_text_centered(buf, lx + 76, ly + 52, "?", rgb(0x35, 0x3D, 0x39), 4, 220);
        draw_text_centered(
            buf,
            lx + 76,
            ly + 90,
            log.location.short_name(),
            rgb(0x6B, 0x74, 0x48),
            1,
            220,
        );
    }

    // Right 13-slot (4 rows of 3 + 1) grid
    let gx0 = 178;
    let gy0 = 26;
    for i in 0..NUM_LOGS {
        let col = (i % 3) as i32;
        let row = (i / 3) as i32;
        let cx = gx0 + col * 42;
        let cy = gy0 + row * 28;
        let unlocked = (state.logs_mask & (1u16 << i)) != 0;
        let bg = if unlocked {
            rgb(0xE0, 0xDD, 0xD0)
        } else {
            rgb(0x22, 0x2B, 0x2E)
        };
        fill_rect(buf, cx, cy, 36, 22, bg);
        if sel == i {
            stroke_rect(buf, cx - 1, cy - 1, 38, 24, rgb(0x3E, 0xC6, 0xD8));
        } else {
            stroke_rect(buf, cx, cy, 36, 22, rgb(0x8E, 0x8B, 0x82));
        }
        let fg = if unlocked {
            rgb(0x17, 0x23, 0x26)
        } else {
            rgb(0x8E, 0x8B, 0x82)
        };
        draw_text_centered(
            buf,
            cx + 18,
            cy + 8,
            if unlocked { "LOG" } else { "?" },
            fg,
            1,
            255,
        );
    }

    draw_text(buf, 246, HEIGHT - 12, "BACK:RETURN", rgb(0xC5, 0xC6, 0xC4));
}

pub fn draw_pause_photos(buf: &FrameBuf, state: &GameState) {
    fill_rect(buf, 0, 0, WIDTH, HEIGHT, rgb(0x0B, 0x13, 0x16));
    draw_text(
        buf,
        14,
        10,
        "INSTANT SNAPSHOTS (PHOTOS)",
        rgb(0xEC, 0xEC, 0xE7),
    );

    let sel = (state.gallery_cursor as usize).min(NUM_PHOTOS - 1);
    let sel_unlocked = (state.photos_mask & (1u8 << sel)) != 0;
    let photo = &PHOTOS[sel];

    // Left magnified Polaroid preview
    let px = 16;
    let py = 26;
    fill_rect(buf, px, py, 130, 134, rgb(0xEC, 0xEC, 0xE7));
    if sel_unlocked {
        draw_polaroid_art(buf, px + 8, py + 8, 114, 88, photo.art);
        draw_text_wrapped(
            buf,
            px + 8,
            py + 102,
            photo.caption,
            19,
            3,
            rgb(0x14, 0x21, 0x25),
        );
    } else {
        fill_rect(buf, px + 8, py + 8, 114, 88, rgb(0x14, 0x1A, 0x1D));
        draw_text_centered(buf, px + 65, py + 42, "?", rgb(0x8E, 0x98, 0x96), 3, 220);
        draw_text_centered(
            buf,
            px + 65,
            py + 108,
            photo.location.short_name(),
            rgb(0x6B, 0x74, 0x48),
            1,
            255,
        );
    }

    // Right 7-slot Polaroid grid (3+3+1)
    let gx0 = 164;
    let gy0 = 26;
    for (i, slot) in PHOTOS.iter().enumerate().take(NUM_PHOTOS) {
        let col = (i % 3) as i32;
        let row = (i / 3) as i32;
        let cx = gx0 + col * 48;
        let cy = gy0 + row * 46;
        let unlocked = (state.photos_mask & (1u8 << i)) != 0;
        fill_rect(buf, cx, cy, 42, 40, rgb(0xEC, 0xEC, 0xE7));
        if unlocked {
            draw_polaroid_art(buf, cx + 3, cy + 3, 36, 26, slot.art);
        } else {
            fill_rect(buf, cx + 3, cy + 3, 36, 26, rgb(0x17, 0x20, 0x22));
            draw_text_centered(buf, cx + 21, cy + 12, "?", rgb(0x9C, 0x9B, 0x92), 1, 255);
        }
        if sel == i {
            stroke_rect(buf, cx - 1, cy - 1, 44, 42, rgb(0x3E, 0xC6, 0xD8));
        }
    }

    draw_text(buf, 246, HEIGHT - 12, "BACK:RETURN", rgb(0xC5, 0xC6, 0xC4));
}

fn draw_polaroid_art(buf: &FrameBuf, x: i32, y: i32, w: i32, h: i32, art: PhotoArt) {
    match art {
        PhotoArt::FerryCampfire => {
            fill_rect(buf, x, y, w, h, rgb(0x14, 0x21, 0x25));
            fill_rect(buf, x, y + h * 2 / 3, w, h / 3, rgb(0x3B, 0x35, 0x2B));
            fill_rect(
                buf,
                x + w / 2 - 4,
                y + h / 2,
                8,
                h / 4,
                rgb(0xEB, 0x8C, 0x34),
            );
        }
        PhotoArt::SeaCaveRift => {
            fill_rect(buf, x, y, w, h, rgb(0x0E, 0x2D, 0x32));
            draw_line(
                buf,
                x + w / 2,
                y + 6,
                x + w / 3,
                y + h - 8,
                rgb(0x3E, 0xC6, 0xD8),
            );
            draw_line(
                buf,
                x + w / 2,
                y + 6,
                x + w * 2 / 3,
                y + h - 8,
                rgb(0x3E, 0xC6, 0xD8),
            );
        }
        PhotoArt::PlazaLantern => {
            fill_rect(buf, x, y, w, h, rgb(0x1F, 0x2B, 0x2C));
            fill_rect(
                buf,
                x + w / 3,
                y + h / 3,
                w / 3,
                h / 2,
                rgb(0x4A, 0x50, 0x3D),
            );
            fill_rect(buf, x + w / 4, y + h / 4, 4, 4, rgb(0xEC, 0xE6, 0x92));
        }
        PhotoArt::ViaductArch => {
            fill_rect(buf, x, y, w, h, rgb(0x1F, 0x2B, 0x2C));
            fill_rect(buf, x, y + h / 2, w, 5, rgb(0x6B, 0x74, 0x48));
            fill_rect(
                buf,
                x + w * 2 / 3,
                y + h / 3,
                8,
                h / 3,
                rgb(0x2A, 0x5D, 0x7A),
            );
        }
        PhotoArt::ChasmLeap => {
            fill_rect(buf, x, y, w, h, rgb(0x14, 0x24, 0x21));
            fill_rect(buf, x, y + h * 2 / 3, w / 3, h / 3, rgb(0x3D, 0x4D, 0x35));
            fill_rect(
                buf,
                x + w * 2 / 3,
                y + h * 2 / 3,
                w / 3,
                h / 3,
                rgb(0x3D, 0x4D, 0x35),
            );
            fill_rect(buf, x + w / 2 - 2, y + h / 3, 4, 8, rgb(0x3E, 0xC6, 0xD8));
        }
        PhotoArt::SignalTower => {
            fill_rect(buf, x, y, w, h, rgb(0x17, 0x24, 0x36));
            draw_line(
                buf,
                x + w / 2,
                y + 6,
                x + w / 3,
                y + h - 4,
                rgb(0x88, 0x9C, 0xA6),
            );
            draw_line(
                buf,
                x + w / 2,
                y + 6,
                x + w * 2 / 3,
                y + h - 4,
                rgb(0x88, 0x9C, 0xA6),
            );
            fill_rect(buf, x + w / 2 - 1, y + 4, 3, 3, rgb(0xE0, 0x2E, 0x24));
        }
        PhotoArt::MeridianDawn => {
            // Layered dawn sky gradient
            let sky_h = (h * 5) / 9;
            let band = (sky_h / 3).max(1);
            fill_rect(buf, x, y, w, band, rgb(0x28, 0x2B, 0x46));
            fill_rect(buf, x, y + band, w, band, rgb(0x7C, 0x43, 0x52));
            fill_rect(
                buf,
                x,
                y + band * 2,
                w,
                sky_h - band * 2,
                rgb(0xDF, 0x8F, 0x4A),
            );
            // Rising sun & horizon shimmer
            let sun_x = x + (w * 5) / 8;
            let sun_r = (w / 10).max(3);
            fill_rect(
                buf,
                sun_x - sun_r,
                y + sky_h - sun_r,
                sun_r * 2,
                sun_r,
                rgb(0xF8, 0xDC, 0x88),
            );
            // Dawn sea + reflections
            let sea_y = y + sky_h;
            let sea_h = h - sky_h;
            fill_rect(buf, x, sea_y, w, sea_h, rgb(0x1D, 0x39, 0x48));
            fill_rect(
                buf,
                sun_x - sun_r,
                sea_y + 2,
                sun_r * 2,
                1,
                rgb(0xF4, 0xCE, 0x74),
            );
            fill_rect(
                buf,
                sun_x - sun_r + 2,
                sea_y + 5,
                (sun_r * 2 - 4).max(2),
                1,
                rgb(0xE2, 0xB4, 0x48),
            );
            // Left headland + Breakwater Point lighthouse silhouette
            let land_y = y + (h * 7) / 10;
            fill_rect(buf, x, land_y, w / 3, y + h - land_y, rgb(0x12, 0x19, 0x20));
            let lh_x = x + w / 7;
            let lh_h = (h / 3).max(8);
            fill_rect(
                buf,
                lh_x,
                land_y - lh_h,
                (w / 16).max(3),
                lh_h,
                rgb(0x1B, 0x23, 0x2C),
            );
            fill_rect(
                buf,
                lh_x,
                land_y - lh_h - 2,
                (w / 16).max(3),
                2,
                rgb(0xEC, 0xE6, 0x92),
            );
            // Distant ferry silhouette on right water
            let fx = x + (w * 2) / 3;
            let fy = sea_y + (sea_h / 3).max(3);
            fill_rect(buf, fx, fy, (w / 5).max(8), 3, rgb(0x17, 0x20, 0x2A));
            fill_rect(
                buf,
                fx + 2,
                fy - 2,
                (w / 8).max(4),
                2,
                rgb(0x28, 0x34, 0x40),
            );
            // Foreground pier + 4 friends standing together watching dawn
            let pier_y = y + h - (h / 6).max(5);
            fill_rect(
                buf,
                x,
                pier_y,
                (w * 3) / 4,
                y + h - pier_y,
                rgb(0x0E, 0x13, 0x18),
            );
            if h >= 40 {
                let accents = [
                    rgb(0x3E, 0xC6, 0xD8), // Maren
                    rgb(0x60, 0xB0, 0x5B), // Toby
                    rgb(0xE2, 0xB4, 0x48), // Theo
                    rgb(0xE0, 0x2E, 0x24), // Nadia
                ];
                let fx0 = x + w / 4;
                for (idx, &acc) in accents.iter().enumerate() {
                    let sx = fx0 + (idx as i32) * 7;
                    fill_rect(buf, sx, pier_y - 10, 4, 10, rgb(0x10, 0x14, 0x19));
                    fill_rect(buf, sx + 1, pier_y - 12, 2, 2, rgb(0x10, 0x14, 0x19));
                    put_px(buf, sx + 1, pier_y - 10, acc);
                    put_px(buf, sx + 2, pier_y - 10, acc);
                }
            }
        }
    }
}

pub fn draw_pause_achievements(buf: &FrameBuf, state: &GameState) {
    fill_rect(buf, 0, 0, WIDTH, HEIGHT, rgb(0x0D, 0x09, 0x10));
    let cnt = state
        .achievements_mask
        .count_ones()
        .min(NUM_ACHIEVEMENTS as u32);
    draw_text(buf, 14, 10, "ACHIEVEMENTS", rgb(0xFF, 0xFF, 0xFF));

    // Progress bar + count
    fill_rect(buf, 92, 11, 90, 4, rgb(0x2B, 0x1D, 0x2D));
    fill_rect(
        buf,
        92,
        11,
        ((cnt as i32) * 90) / 13,
        4,
        rgb(0xE0, 0x2E, 0x24),
    );

    let sel = (state.gallery_cursor as usize).min(NUM_ACHIEVEMENTS - 1);
    for i in 0..NUM_ACHIEVEMENTS {
        let col = (i % 5) as i32;
        let row = (i / 5) as i32;
        let cx = 14 + col * 58;
        let cy = 24 + row * 32;
        let unlocked = (state.achievements_mask & (1u16 << i)) != 0;
        let bg = if unlocked {
            rgb(0x34, 0x19, 0x36)
        } else {
            rgb(0x16, 0x14, 0x19)
        };
        fill_pill(buf, cx, cy, 52, 26, bg, 255);
        if sel == i {
            stroke_pill(buf, cx, cy, 52, 26, rgb(0x3E, 0xC6, 0xD8));
        } else {
            stroke_pill(buf, cx, cy, 52, 26, rgb(0x41, 0x3D, 0x3F));
        }
        let tc = if unlocked {
            rgb(0xE2, 0xB4, 0x48)
        } else {
            rgb(0x6C, 0x6A, 0x70)
        };
        draw_text_centered(
            buf,
            cx + 26,
            cy + 10,
            if unlocked { "UNLOCKED" } else { "LOCKED" },
            tc,
            1,
            255,
        );
    }

    // Selected detail strip at bottom
    let a = &ACHIEVEMENTS[sel];
    let unlocked = (state.achievements_mask & (1u16 << sel)) != 0;
    fill_pill(buf, 14, 124, WIDTH - 28, 38, rgb(0x18, 0x12, 0x1D), 240);
    draw_text(
        buf,
        22,
        130,
        a.title,
        if unlocked {
            rgb(0xE2, 0xB4, 0x48)
        } else {
            rgb(0xFF, 0xFF, 0xFF)
        },
    );
    draw_text(buf, 22, 142, a.desc, rgb(0xC5, 0xC6, 0xC4));
    draw_text(
        buf,
        22,
        152,
        if unlocked { a.date_tag } else { "LOCKED" },
        rgb(0x88, 0x8C, 0x86),
    );
    draw_text(buf, 246, HEIGHT - 12, "BACK:RETURN", rgb(0xC5, 0xC6, 0xC4));
}

pub fn draw_quit_confirm(buf: &FrameBuf, state: &GameState) {
    fill_rect_alpha(buf, 0, 0, WIDTH, HEIGHT, rgb(0x06, 0x0A, 0x0C), 215);
    fill_rect(buf, 58, 62, 204, 58, rgb(0x14, 0x20, 0x24));
    stroke_rect(buf, 58, 62, 204, 58, rgb(0x97, 0x9A, 0x95));
    draw_text_centered(
        buf,
        WIDTH / 2,
        74,
        "QUIT TO THE MAIN MENU?",
        rgb(0xFF, 0xFF, 0xFF),
        1,
        255,
    );

    let confirm_sel = state.menu_idx == 0;
    if confirm_sel {
        draw_dry_brush_swath(buf, 84, 96, 56, 12, state.tick);
        draw_text_centered(buf, 112, 99, "CONFIRM", rgb(0x24, 0x2E, 0x1C), 1, 255);
        draw_text_centered(buf, 204, 99, "CANCEL", rgb(0xE8, 0xE8, 0xE6), 1, 255);
    } else {
        draw_text_centered(buf, 112, 99, "CONFIRM", rgb(0xE8, 0xE8, 0xE6), 1, 255);
        draw_dry_brush_swath(buf, 176, 96, 56, 12, state.tick);
        draw_text_centered(buf, 204, 99, "CANCEL", rgb(0x24, 0x2E, 0x1C), 1, 255);
    }
}

fn draw_centered_wrapped(
    buf: &FrameBuf,
    cx: i32,
    y0: i32,
    text: &str,
    max_cols: usize,
    max_lines: usize,
    color: u32,
) {
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut line_idx = 0;
    while start < bytes.len() && line_idx < max_lines {
        while start < bytes.len() && bytes[start] == b' ' {
            start += 1;
        }
        if start >= bytes.len() {
            break;
        }
        let remain = bytes.len() - start;
        let end = if remain <= max_cols {
            bytes.len()
        } else {
            let mut cut = start + max_cols;
            while cut > start && bytes[cut] != b' ' {
                cut -= 1;
            }
            if cut == start { start + max_cols } else { cut }
        };
        if let Ok(slice) = core::str::from_utf8(&bytes[start..end]) {
            draw_text_centered(buf, cx, y0 + (line_idx as i32) * 9, slice, color, 1, 255);
        }
        start = end;
        line_idx += 1;
    }
}

pub fn draw_epilogue(buf: &FrameBuf, state: &GameState) {
    fill_rect(buf, 0, 0, WIDTH, HEIGHT, rgb(0x0B, 0x11, 0x15));
    let (title, fates, bonds) = ending_summary(state.flags, state.affinity, state.loop_count);

    fill_rect(buf, 20, 18, 92, 106, rgb(0xEC, 0xEC, 0xE7));
    draw_polaroid_art(buf, 26, 24, 80, 68, PhotoArt::MeridianDawn);
    draw_centered_wrapped(buf, 66, 95, title, 14, 3, rgb(0x14, 0x21, 0x25));

    draw_text(
        buf,
        126,
        22,
        "EPILOGUE // BREAKWATER",
        rgb(0x3E, 0xC6, 0xD8),
    );
    draw_text_wrapped(buf, 126, 40, fates, 29, 4, rgb(0xFF, 0xFF, 0xFF));
    draw_text_wrapped(buf, 126, 86, bonds, 29, 4, rgb(0x60, 0xB0, 0x5B));

    draw_text_centered(
        buf,
        WIDTH / 2,
        152,
        "PRESS OK TO CONTINUE",
        rgb(0xE2, 0xB4, 0x48),
        1,
        255,
    );
}

pub fn draw_loop_twist(buf: &FrameBuf, state: &GameState) {
    fill_rect(buf, 0, 0, WIDTH, HEIGHT, rgb(0x04, 0x05, 0x07));
    // Radio wave crackle
    for x in 40..280 {
        let wave = (((x * 13 + state.tick as i32 * 5) ^ (x << 2)) & 7) - 3;
        put_px(buf, x, 64 + wave, rgb(0xE0, 0x2E, 0x24));
    }
    draw_text_centered(
        buf,
        WIDTH / 2,
        34,
        "FERRY DECK // 05:12 AM",
        rgb(0x9C, 0xA6, 0xA4),
        1,
        255,
    );
    draw_text_centered(
        buf,
        WIDTH / 2,
        84,
        "THE RADIO CRACKLES BACK ON...",
        rgb(0xFF, 0xFF, 0xFF),
        1,
        255,
    );
    draw_text_centered(
        buf,
        WIDTH / 2,
        98,
        "CONTINUE TIMELINE (NG+)",
        rgb(0x3E, 0xC6, 0xD8),
        1,
        255,
    );
    draw_text_centered(
        buf,
        WIDTH / 2,
        134,
        "PRESS OK FOR NEXT LOOP",
        rgb(0xE2, 0xB4, 0x48),
        1,
        255,
    );
}
