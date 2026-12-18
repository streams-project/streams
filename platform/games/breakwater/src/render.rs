#![forbid(unsafe_code)]

//! Gouache-backed 2.5D renderer with articulated shaded characters, atmospheric polish,
//! reactive pocket radio oscilloscope, weathered signposts, and tailed speech bubbles.

use crate::font::{
    FrameBuf, draw_bubble_tail, draw_circle_outline, draw_line, draw_radial_glow, draw_text,
    draw_text_centered, draw_text_wrapped, fill_circle, fill_pill, fill_rect, fill_rect_alpha,
    put_px, put_px_alpha, rgb, stroke_pill, stroke_rect, text_width,
};
use crate::story::{ANOMALIES, find_node};
use crate::textures::blit_texture;
use crate::types::{
    Act, ChoiceTone, GameState, HEIGHT, LocationId, NONE_NODE, ScreenMode, WIDTH, flags,
};
use crate::world::{HotspotKind, LOCATION_THEMES, floor_y, hotspots_for, nearest_hotspot};

#[inline]
fn tri64(t: i32) -> i32 {
    let m = t.rem_euclid(128);
    if m < 64 { m } else { 127 - m }
}

#[derive(Clone, Copy)]
struct CharStyle {
    coat_main: u32,
    coat_shade: u32,
    collar: u32,
    hair_main: u32,
    hair_hi: u32,
    has_pack: bool,
    has_beanie: bool,
}

pub fn draw_world(buf: &FrameBuf, state: &GameState) {
    let theme = &LOCATION_THEMES[state.location as usize];
    let crane = state.cam_crane_y as i32;

    // 1. Blit Nano Banana hand-painted gouache backdrop (160x90 32-color RLE -> 320x180 2x)
    blit_texture(state.location as usize, buf);

    // 2. Soft screen-edge nocturnal vignette (top/bottom narrow feathered bands)
    fill_rect_alpha(buf, 0, 0, WIDTH, 6, rgb(0x04, 0x07, 0x09), 90);
    fill_rect_alpha(buf, 0, 6, WIDTH, 6, rgb(0x04, 0x07, 0x09), 42);
    fill_rect_alpha(buf, 0, HEIGHT - 6, WIDTH, 6, rgb(0x04, 0x07, 0x09), 96);

    // 3. Drifting nocturnal coastal mist wash
    let mist_x = ((state.tick as i32) >> 1) % 160;
    fill_rect_alpha(
        buf,
        0,
        (108 + (crane >> 1)).min(HEIGHT - 10),
        WIDTH,
        7,
        theme.mist_color,
        22,
    );
    fill_rect_alpha(
        buf,
        (mist_x - 24).max(0),
        (128 + (crane >> 1)).min(HEIGHT - 8),
        180,
        5,
        theme.mist_color,
        20,
    );

    // 4. Flickering additive radial lantern/beacon glow & fireflies
    let (lx, ly) = theme.lantern_xy;
    let flicker = 68 + ((state.tick / 6) & 7) * 3;
    draw_radial_glow(
        buf,
        lx,
        ly + (crane >> 1),
        25,
        (theme.lantern_r, theme.lantern_g, theme.lantern_b),
        flicker,
    );

    for i in 0..10i32 {
        let fx = (i * 53 + 21 + (state.tick as i32 / 3) * if (i & 1) == 0 { 1 } else { -1 })
            .rem_euclid(WIDTH);
        let fy = 74 + ((tri64(state.tick as i32 / 2 + i * 19) * 58) >> 6);
        let alpha = if ((state.tick as i32 / 8 + i) & 3) == 0 {
            225
        } else {
            110
        };
        put_px_alpha(buf, fx, fy, rgb(0xEC, 0xE6, 0x92), alpha);
    }

    // 5. Diegetic accents aligned over the painted plates
    draw_location_accents(buf, state, crane);

    // 6. Interactive hotspots & articulated characters during gameplay/pause
    if state.mode != ScreenMode::Title
        && state.mode != ScreenMode::MainMenu
        && state.mode != ScreenMode::Options
    {
        draw_world_hotspots(buf, state, crane);
        draw_characters(buf, state, crane);
    }

    // 7. Dimensional rift / Meridian echo glitch shimmer
    if state.glitch_ticks > 0 {
        let gy = ((state.tick as i32 * 29) % (HEIGHT - 18)).abs();
        fill_rect_alpha(buf, 0, gy, WIDTH, 5, rgb(0xBE, 0xB5, 0xD4), 125);
        fill_rect_alpha(
            buf,
            0,
            (gy + 34) % HEIGHT,
            WIDTH,
            3,
            rgb(0x3E, 0xC6, 0xD8),
            115,
        );
    }
}

fn draw_location_accents(buf: &FrameBuf, state: &GameState, crane: i32) {
    match state.location {
        LocationId::SeaCaves => {
            // Shimmering dimensional triangular rift in central cavern
            let rx = 170;
            let ry = 90 + (crane >> 1);
            let pulse = ((state.tick / 6) & 3) as i32;
            let rift_col = if (state.flags & (1u64 << flags::RIFT_OPENED)) != 0 {
                rgb(0xBE, 0xB5, 0xD4)
            } else {
                rgb(0x3E, 0xC6, 0xD8)
            };
            draw_line(buf, rx, ry - 18 - pulse, rx - 13, ry + 12, rift_col);
            draw_line(buf, rx, ry - 18 - pulse, rx + 13, ry + 12, rift_col);
            draw_line(buf, rx - 13, ry + 12, rx + 13, ry + 12, rift_col);
            if (state.flags & (1u64 << flags::RIFT_OPENED)) != 0 || state.glitch_ticks > 0 {
                // Translucent Meridian echo shimmer inside rift
                fill_rect_alpha(buf, rx - 3, ry - 6, 7, 15, rgb(0xFF, 0xFF, 0xFF), 75);
                draw_circle_outline(buf, rx, ry, 18 + pulse, rgb(0x3E, 0xC6, 0xD8), 120);
            }
        }
        LocationId::FoghornPlaza => {
            let unlocked = (state.flags & (1u64 << flags::VAULT_UNLOCKED)) != 0;
            if unlocked {
                draw_circle_outline(
                    buf,
                    196,
                    124 + crane,
                    5 + ((state.tick / 12) & 1) as i32,
                    rgb(0xB7, 0x84, 0xE8),
                    220,
                );
            }
        }
        LocationId::RelayViaduct => {
            // Weathered wooden painted trail signposts — muted so they sit naturally in fog,
            // and tucked cleanly out of sight while dialogue choice bubbles are active.
            if state.active_node == NONE_NODE {
                let sx = 18;
                let sy = 64 + crane;
                fill_rect(buf, sx + 14, sy - 2, 2, 54, rgb(0x28, 0x2B, 0x22));
                // Upper weathered mustard-ochre plank: BREAKWATER>
                fill_rect(buf, sx, sy, 74, 11, rgb(0x73, 0x6D, 0x35));
                stroke_rect(buf, sx, sy, 74, 11, rgb(0x2B, 0x2D, 0x1D));
                draw_text(buf, sx + 4, sy + 2, "BREAKWATER>", rgb(0xEF, 0xEC, 0xDC));
                // Lower olive-moss plank: <RELAY
                fill_rect(buf, sx - 4, sy + 13, 46, 11, rgb(0x55, 0x5C, 0x32));
                stroke_rect(buf, sx - 4, sy + 13, 46, 11, rgb(0x24, 0x28, 0x1C));
                draw_text(buf, sx, sy + 15, "<RELAY", rgb(0xE8, 0xE5, 0xD4));
            }
            // Blinking crimson beacon atop bunker tower
            if (state.tick / 12) & 1 == 0 {
                fill_circle(buf, 260, 26 + crane, 3, rgb(0xE0, 0x2E, 0x24), 235);
            }
        }
        LocationId::SignalTower => {
            let beacon = if (state.tick / 15) & 1 == 0 {
                rgb(0xE0, 0x2E, 0x24)
            } else {
                rgb(0xE2, 0xB4, 0x48)
            };
            fill_circle(buf, 196, 18 + crane, 3, beacon, 255);
        }
        LocationId::KeepersVault => {
            draw_circle_outline(
                buf,
                168,
                86,
                20 + ((state.tick / 14) & 1) as i32,
                rgb(0x3E, 0xC6, 0xD8),
                185,
            );
        }
        _ => {}
    }
}

fn draw_world_hotspots(buf: &FrameBuf, state: &GameState, crane: i32) {
    let active = nearest_hotspot(state.location, state.player_x, state.flags);
    for h in hotspots_for(state.location) {
        if h.requires_flag != crate::types::NONE_FLAG
            && (state.flags & (1u64 << h.requires_flag)) == 0
        {
            continue;
        }
        if h.hide_if_flag != crate::types::NONE_FLAG
            && (state.flags & (1u64 << h.hide_if_flag)) != 0
        {
            continue;
        }
        let already = match h.kind {
            HotspotKind::Log { log_id } => (state.logs_mask & (1u16 << log_id)) != 0,
            HotspotKind::Photo { photo_id } => (state.photos_mask & (1u8 << photo_id)) != 0,
            _ => false,
        };
        let hx = h.x as i32;
        let hy = floor_y(state.location, hx) + (h.y_offset as i32) + crane;
        if !already {
            let col = match h.kind {
                HotspotKind::Log { .. } => rgb(0xE2, 0xB4, 0x48),
                HotspotKind::Photo { .. } => rgb(0x3E, 0xC6, 0xD8),
                HotspotKind::Door { .. } | HotspotKind::Path { .. } => rgb(0xFF, 0xFF, 0xFF),
                HotspotKind::Jump { .. } => rgb(0x91, 0xA1, 0x6F),
                HotspotKind::Talk { .. } => rgb(0xE0, 0x2E, 0x24),
            };
            draw_circle_outline(buf, hx, hy, 4 + ((state.tick / 15) & 1) as i32, col, 200);
        }
    }

    if state.active_node == NONE_NODE
        && !state.radio_open
        && let Some(h) = active
    {
        let hx = h.x as i32;
        let hy = floor_y(state.location, hx) + (h.y_offset as i32) - 20 + crane;
        let label = h.kind.badge_label();
        let bw = text_width(label, 1) + 12;
        let bx = (hx - bw / 2).clamp(4, (WIDTH - bw - 4).max(4));
        let by = hy.clamp(22, HEIGHT - 34);
        fill_pill(buf, bx, by, bw, 13, rgb(0x10, 0x18, 0x1D), 232);
        stroke_pill(buf, bx, by, bw, 13, rgb(0xFF, 0xFF, 0xFF));
        draw_text_centered(
            buf,
            bx + bw / 2,
            by + 3,
            label,
            rgb(0xFF, 0xFF, 0xFF),
            1,
            255,
        );
        fill_rect(buf, bx + bw - 5, by - 3, 5, 4, rgb(0x3E, 0xC6, 0xD8));
    }
}

/// Articulated shaded pixel-art character sprite (~12x26 px) with breathing bob, stride,
/// swinging arm, coat fold shading, optional backpack/beanie, and grounded shadow.
fn draw_character_styled(
    buf: &FrameBuf,
    x: i32,
    y: i32,
    style: CharStyle,
    walk_phase: u8,
    facing: i8,
    tick: u32,
) {
    // Ground contact elliptical shadow
    fill_rect_alpha(buf, x - 6, y - 1, 13, 2, rgb(0x04, 0x07, 0x09), 175);
    fill_rect_alpha(buf, x - 4, y + 1, 9, 1, rgb(0x04, 0x07, 0x09), 115);

    let is_walking = walk_phase > 0;
    let phase = ((walk_phase / 6) & 3) as i32;
    let (leg_f, leg_b, arm_swing) = if !is_walking {
        (0, 0, 0)
    } else {
        match phase {
            0 => (2, -2, -2),
            1 => (1, -1, -1),
            2 => (-2, 2, 2),
            _ => (-1, 1, 1),
        }
    };
    let bob = if !is_walking && ((tick / 28) & 1) == 1 {
        1
    } else {
        0
    };
    let f = if facing >= 0 { 1 } else { -1 };

    // Backpack (worn on opposite side of facing)
    if style.has_pack {
        let px = if f > 0 { x - 6 } else { x + 3 };
        fill_rect(buf, px, y - 19 + bob, 3, 8, rgb(0x3E, 0x4B, 0x54));
        fill_rect(buf, px, y - 19 + bob, 3, 2, rgb(0x5B, 0x6A, 0x74));
    }

    // Legs & boots
    let pants = rgb(0x1E, 0x25, 0x30);
    let boot = rgb(0x10, 0x13, 0x19);
    fill_rect(buf, x - 3 + leg_b, y - 9, 2, 7, pants);
    fill_rect(buf, x - 3 + leg_b, y - 2, 3, 2, boot);
    fill_rect(buf, x + 1 + leg_f, y - 9, 2, 7, rgb(0x28, 0x31, 0x3E));
    fill_rect(buf, x + 1 + leg_f, y - 2, 3, 2, boot);

    // Coat / parka with dark outline rim & 2-tone hem/fold shading
    let ty = y - 20 + bob;
    fill_rect(buf, x - 4, ty, 9, 12, rgb(0x0B, 0x0E, 0x12));
    fill_rect(buf, x - 3, ty + 1, 7, 10, style.coat_main);
    // Shaded back side of coat + lower hem
    let shade_x = if f > 0 { x - 3 } else { x + 2 };
    fill_rect(buf, shade_x, ty + 2, 2, 9, style.coat_shade);
    fill_rect(buf, x - 3, ty + 9, 7, 2, style.coat_shade);
    // Collar / scarf accent
    fill_rect(buf, x - 2, ty + 1, 5, 2, style.collar);

    // Swinging foreground sleeve/arm
    let arm_x = x + arm_swing;
    fill_rect(buf, arm_x - 1, ty + 3, 2, 6, style.coat_main);
    put_px(buf, arm_x, ty + 9, rgb(0xE8, 0xC2, 0xA8));

    // Neck & expressive head
    let hy = y - 26 + bob;
    fill_rect(buf, x - 2, hy, 5, 6, rgb(0xE8, 0xC2, 0xA8));
    put_px(buf, x - 1, hy + 5, rgb(0xC9, 0x9C, 0x80)); // chin shadow
    // Eye pixel facing walking direction
    put_px(buf, x + f * 2, hy + 2, rgb(0x16, 0x19, 0x1F));

    // Hair / knit beanie with crown highlight
    fill_rect(buf, x - 3, hy - 2, 7, 3, style.hair_main);
    fill_rect(buf, x - 2, hy - 3, 5, 1, style.hair_hi);
    if f > 0 {
        fill_rect(buf, x - 3, hy + 1, 2, 4, style.hair_main);
        put_px(buf, x + 2, hy, style.hair_hi);
    } else {
        fill_rect(buf, x + 2, hy + 1, 2, 4, style.hair_main);
        put_px(buf, x - 2, hy, style.hair_hi);
    }
    if style.has_beanie {
        fill_rect(buf, x - 3, hy - 3, 6, 2, style.collar);
    }
}

fn draw_characters(buf: &FrameBuf, state: &GameState, crane: i32) {
    let jump_arc = if state.jump_ticks > 0 {
        let t = state.jump_ticks as i32;
        ((t * (24 - t)) / 10).max(0)
    } else {
        0
    };

    let toby_style = CharStyle {
        coat_main: rgb(0x60, 0xB0, 0x5B),
        coat_shade: rgb(0x3F, 0x7A, 0x3C),
        collar: rgb(0x88, 0xC9, 0x82),
        hair_main: rgb(0x28, 0x20, 0x1B),
        hair_hi: rgb(0x4C, 0x3B, 0x31),
        has_pack: false,
        has_beanie: false,
    };
    let tx = state.toby_x as i32;
    let ty = floor_y(state.location, tx) + crane;
    draw_character_styled(
        buf,
        tx,
        ty,
        toby_style,
        state.walk_frame,
        state.player_facing,
        state.tick.wrapping_add(14),
    );

    match state.location {
        LocationId::SignalTower if (state.flags & (1u64 << flags::THEO_RESCUED)) == 0 => {
            let nx = 205;
            let ny = floor_y(LocationId::SignalTower, nx) + crane;
            draw_character_styled(
                buf,
                nx,
                ny,
                CharStyle {
                    coat_main: rgb(0xE2, 0xB4, 0x48),
                    coat_shade: rgb(0x9E, 0x76, 0x28),
                    collar: rgb(0xC8, 0x5A, 0x32),
                    hair_main: rgb(0x3D, 0x2A, 0x1D),
                    hair_hi: rgb(0x5E, 0x43, 0x30),
                    has_pack: false,
                    has_beanie: true,
                },
                0,
                -1,
                state.tick,
            );
        }
        LocationId::BreakwaterBunker => {
            let nx = 224;
            let ny = floor_y(LocationId::BreakwaterBunker, nx) + crane;
            draw_character_styled(
                buf,
                nx,
                ny,
                CharStyle {
                    coat_main: rgb(0xB8, 0x2E, 0x2B),
                    coat_shade: rgb(0x7A, 0x1B, 0x20),
                    collar: rgb(0xE0, 0x2E, 0x24),
                    hair_main: rgb(0x1E, 0x16, 0x18),
                    hair_hi: rgb(0x3C, 0x2D, 0x31),
                    has_pack: false,
                    has_beanie: false,
                },
                0,
                -1,
                state.tick,
            );
        }
        LocationId::FerryCove if state.act == Act::Flashback => {
            let cx = 148;
            let cy = floor_y(LocationId::FerryCove, cx) + crane;
            draw_character_styled(
                buf,
                cx,
                cy,
                CharStyle {
                    coat_main: rgb(0xE8, 0xE8, 0xE6),
                    coat_shade: rgb(0xAE, 0xB0, 0xAD),
                    collar: rgb(0x3E, 0xC6, 0xD8),
                    hair_main: rgb(0x32, 0x2C, 0x26),
                    hair_hi: rgb(0x57, 0x4E, 0x45),
                    has_pack: false,
                    has_beanie: false,
                },
                0,
                -1,
                state.tick,
            );
        }
        _ => {}
    }

    let maren_style = CharStyle {
        coat_main: rgb(0xD8, 0x3A, 0x32),
        coat_shade: rgb(0x98, 0x23, 0x20),
        collar: rgb(0xF0, 0x7A, 0x68),
        hair_main: rgb(0x3E, 0xC6, 0xD8),
        hair_hi: rgb(0x78, 0xEC, 0xF5),
        has_pack: true,
        has_beanie: false,
    };
    let mx = state.player_x as i32;
    let my = floor_y(state.location, mx) - jump_arc + crane;
    draw_character_styled(
        buf,
        mx,
        my,
        maren_style,
        state.walk_frame,
        state.player_facing,
        state.tick,
    );
}

pub fn draw_gameplay_hud(buf: &FrameBuf, state: &GameState) {
    let pcol = if state.radio_open {
        rgb(0x3E, 0xC6, 0xD8)
    } else {
        rgb(0xFF, 0xFF, 0xFF)
    };
    stroke_rect(buf, 10, 10, 3, 9, pcol);
    stroke_rect(buf, 15, 10, 3, 9, pcol);

    if !state.radio_open {
        let loc_name = state.location.short_name();
        let nw = text_width(loc_name, 1) + 8;
        fill_pill(buf, WIDTH - nw - 8, 8, nw, 11, rgb(0x0B, 0x0D, 0x11), 195);
        draw_text(buf, WIDTH - nw - 4, 10, loc_name, rgb(0xEC, 0xEC, 0xE7));
    }

    if let Some(node) = find_node(state.active_node) {
        if let Some(ghost) = node.ghost_text {
            let gy = if node.choices.is_some() { 71 } else { 44 };
            let scale = if ghost.len() > 14 { 1 } else { 2 };
            draw_text_centered(buf, WIDTH / 2, gy, ghost, rgb(0xFF, 0xFF, 0xFF), scale, 225);
        }

        if let Some(pip_spk) = node.radio_pip {
            let pip_x = (WIDTH / 2 + 56).clamp(30, WIDTH - 20);
            if (state.tick / 10) & 1 == 0 {
                fill_pill(buf, pip_x, 34, 12, 9, pip_spk.color(), 235);
                fill_rect(buf, pip_x + 3, 37, 6, 2, rgb(0xFF, 0xFF, 0xFF));
            }
        }

        if let Some(choices) = node.choices {
            draw_choice_bubbles(buf, state, &choices, node.duration_ticks);
        }

        if state.opt_subtitles {
            draw_subtitle_pill(buf, node);
        }
    } else if !state.radio_open {
        fill_pill(buf, 8, HEIGHT - 16, 228, 12, rgb(0x0B, 0x0D, 0x11), 185);
        draw_text(
            buf,
            12,
            HEIGHT - 13,
            "L/R:WALK  UP:RADIO  OK:ACT  BACK:MAP",
            rgb(0xC5, 0xC6, 0xC4),
        );
    }

    if state.radio_open {
        draw_radio_overlay(buf, state);
    }

    if state.toast_ticks > 0 && !state.radio_open && state.active_node == NONE_NODE {
        let msg = match state.toast_kind {
            1 => "FIELD LOG COLLECTED",
            2 => "SNAPSHOT CAPTURED",
            3 => "ANOMALY TUNED",
            4 => "ACHIEVEMENT UNLOCKED",
            5 => "LOCKED - EXPLORE MORE",
            _ => "SAVED",
        };
        let tw = text_width(msg, 1) + 12;
        fill_pill(buf, WIDTH - tw - 8, 22, tw, 12, rgb(0x14, 0x21, 0x25), 230);
        stroke_pill(buf, WIDTH - tw - 8, 22, tw, 12, rgb(0x3E, 0xC6, 0xD8));
        draw_text(buf, WIDTH - tw - 2, 25, msg, rgb(0xFF, 0xFF, 0xFF));
    }

    if state.saving_ticks > 0 {
        crate::ui::draw_saving_banner(buf, state.tick);
    }
}

fn draw_choice_bubbles(
    buf: &FrameBuf,
    state: &GameState,
    choices: &[crate::types::DialogueChoice; 3],
    max_ticks: u16,
) {
    let mx = (state.player_x as i32).clamp(86, WIDTH - 86);
    let bob = if ((state.tick / 16) & 1) == 0 { 0 } else { -1 };

    for (i, ch) in choices.iter().enumerate() {
        let selected = state.choice_cursor as usize == i;
        let (fill, txt_col) = match ch.tone {
            ChoiceTone::Olive => (rgb(0x4A, 0x5E, 0x35), rgb(0xD4, 0xE0, 0x59)),
            ChoiceTone::Slate => (rgb(0x3B, 0x3C, 0x4E), rgb(0xFF, 0xFF, 0xFF)),
            ChoiceTone::Brown => (rgb(0x5C, 0x47, 0x34), rgb(0xF6, 0xEE, 0xDE)),
        };
        let bw = text_width(ch.label, 1) + 16;
        let max_x = (WIDTH - bw - 6).max(6);
        let (bx, mut by) = match i {
            0 => ((mx - bw / 2).clamp(6, max_x), 22),
            1 => ((mx - bw - 8).clamp(6, (WIDTH / 2 - bw - 4).max(6)), 44),
            _ => ((mx + 8).clamp((WIDTH / 2 + 4).min(max_x), max_x), 44),
        };
        if selected {
            by += bob;
        }
        let alpha = if selected { 246 } else { 205 };
        fill_pill(buf, bx, by, bw, 15, fill, alpha);
        let border = if selected {
            stroke_pill(buf, bx, by, bw, 15, rgb(0xFF, 0xFF, 0xFF));
            draw_text(buf, bx + 4, by + 4, ">", rgb(0xFF, 0xFF, 0xFF));
            draw_text(buf, bx + 11, by + 4, ch.label, txt_col);
            Some(rgb(0xFF, 0xFF, 0xFF))
        } else {
            draw_text(buf, bx + 8, by + 4, ch.label, txt_col);
            None
        };
        // Downward pointer tail toward Maren
        let tip_x = (bx + bw / 2).clamp(bx + 8, bx + bw - 8);
        draw_bubble_tail(buf, tip_x, by + 15, fill, border, alpha);
    }

    let denom = max_ticks.max(1) as i32;
    let rem = state.node_timer as i32;
    let bar_w = 96;
    let filled = ((rem * bar_w) / denom).clamp(0, bar_w);
    let bx = (mx - bar_w / 2).clamp(10, WIDTH - bar_w - 10);
    fill_rect_alpha(buf, bx, 65, bar_w, 2, rgb(0x10, 0x14, 0x18), 195);
    fill_rect(buf, bx, 65, filled, 2, rgb(0x3E, 0xC6, 0xD8));
}

fn draw_subtitle_line(
    buf: &FrameBuf,
    y: i32,
    speaker: crate::types::Speaker,
    line: &str,
    max_lines: usize,
) {
    let prefix = speaker.name();
    draw_text(buf, 22, y, prefix, speaker.color());
    let colon_x = 22 + text_width(prefix, 1);
    draw_text(buf, colon_x, y, ":", rgb(0xFF, 0xFF, 0xFF));
    let text_x = colon_x + 9;
    let max_cols = ((WIDTH - 22 - text_x) / 6).max(20) as usize;
    draw_text_wrapped(
        buf,
        text_x,
        y,
        line,
        max_cols,
        max_lines,
        rgb(0xFF, 0xFF, 0xFF),
    );
}

fn draw_subtitle_pill(buf: &FrameBuf, node: &crate::types::StoryNode) {
    let has_sec = node.secondary_speaker.is_some() && !node.secondary_line.is_empty();
    let pill_h = if has_sec { 40 } else { 29 };
    let py = HEIGHT - pill_h - 6;
    fill_pill(buf, 16, py, WIDTH - 32, pill_h, rgb(0x0B, 0x0D, 0x11), 228);

    let mut y = py + 5;
    if let Some(sec_spk) = node.secondary_speaker
        && !node.secondary_line.is_empty()
    {
        draw_subtitle_line(buf, y, sec_spk, node.secondary_line, 1);
        y += 11;
    }
    draw_subtitle_line(buf, y, node.speaker, node.line, 2);
}

fn draw_radio_overlay(buf: &FrameBuf, state: &GameState) {
    let rx = 58;
    let ry = 10;
    let rw = 204;
    let rh = 42;
    fill_pill(buf, rx, ry, rw, rh, rgb(0x0C, 0x13, 0x17), 240);

    // Closest anomaly in current location for proximity-reactive oscilloscope
    let mut nearest_dist = 999i32;
    let mut matched = None;
    for a in ANOMALIES.iter() {
        if a.location == state.location && (!a.ng_plus_only || state.loop_count >= 1) {
            let d = (a.freq_tenths as i32 - state.radio_freq as i32).abs();
            if d < nearest_dist {
                nearest_dist = d;
            }
            if d <= 2 && matched.is_none() {
                matched = Some(a);
            }
        }
    }

    let bezel_col = if matched.is_some() {
        rgb(0x3E, 0xC6, 0xD8)
    } else if nearest_dist <= 12 {
        rgb(0xE2, 0xB4, 0x48)
    } else {
        rgb(0x4E, 0x6A, 0x73)
    };
    stroke_pill(buf, rx, ry, rw, rh, bezel_col);

    // Frequency readout (`XXX.X MHZ`)
    let whole = state.radio_freq / 10;
    let frac = state.radio_freq % 10;
    let mut fbuf = [b' '; 9];
    fbuf[0] = if whole >= 100 { b'1' } else { b' ' };
    fbuf[1] = b'0' + ((whole / 10) % 10) as u8;
    fbuf[2] = b'0' + (whole % 10) as u8;
    fbuf[3] = b'.';
    fbuf[4] = b'0' + frac as u8;
    fbuf[5] = b' ';
    fbuf[6] = b'M';
    fbuf[7] = b'H';
    fbuf[8] = b'Z';
    if let Ok(fstr) = core::str::from_utf8(&fbuf) {
        let fcol = if matched.is_some() {
            rgb(0x3E, 0xC6, 0xD8)
        } else {
            rgb(0xEC, 0xEC, 0xE7)
        };
        draw_text(buf, rx + 8, ry + 5, fstr, fcol);
    }

    // Oscilloscope window responding continuously to carrier proximity
    fill_rect(buf, rx + 78, ry + 4, 118, 12, rgb(0x06, 0x0A, 0x0C));
    let wave_col = if matched.is_some() {
        rgb(0x3E, 0xC6, 0xD8)
    } else if nearest_dist <= 12 {
        rgb(0xE2, 0xB4, 0x48)
    } else {
        rgb(0x60, 0xB0, 0x5B)
    };
    for wx in 0..114 {
        let carrier = (tri64(wx * 5 + (state.tick as i32) * 3) - 32) / 8;
        let noise = (((wx * 37 + state.tick as i32 * 13) ^ (wx << 3)) & 7) - 3;
        let amp = if matched.is_some() {
            carrier
        } else if nearest_dist <= 12 {
            (carrier * 2 + noise) / 3
        } else {
            noise
        };
        put_px(buf, rx + 80 + wx, ry + 10 + amp.clamp(-4, 4), wave_col);
    }

    // Graduated 88.0 .. 108.0 MHz tuning rail + needle
    let bar_x = rx + 10;
    let bar_w = rw - 20;
    fill_rect(buf, bar_x, ry + 22, bar_w, 2, rgb(0x2F, 0x3D, 0x42));
    for t in 0..=10 {
        let tx = bar_x + (t * bar_w) / 10;
        fill_rect(buf, tx, ry + 20, 1, 5, rgb(0x6C, 0x7A, 0x7E));
    }
    let needle = (((state.radio_freq as i32 - 880) * bar_w) / 200).clamp(0, bar_w - 2);
    fill_rect(buf, bar_x + needle, ry + 18, 2, 10, rgb(0xE0, 0x2E, 0x24));
    put_px(buf, bar_x + needle, ry + 22, rgb(0xFF, 0xFF, 0xFF));

    if let Some(a) = matched {
        draw_text_centered(
            buf,
            rx + rw / 2,
            ry + 31,
            a.title,
            rgb(0x3E, 0xC6, 0xD8),
            1,
            255,
        );
    } else if nearest_dist <= 12 {
        draw_text_centered(
            buf,
            rx + rw / 2,
            ry + 31,
            "CARRIER NEAR - FINE TUNE L/R",
            rgb(0xE2, 0xB4, 0x48),
            1,
            255,
        );
    } else {
        draw_text_centered(
            buf,
            rx + rw / 2,
            ry + 31,
            "L/R:TUNE  OK:LOCK  BACK:CLOSE",
            rgb(0x8E, 0x98, 0x96),
            1,
            255,
        );
    }
}
