//! The colour a billboard's picture throws on the page behind it.
//!
//! The rule is one rule in three places, because three painters read the pixels: here, the desktop
//! window's painter (`apps/desktop/src/main.rs`) and the Mac app
//! (`apps/apple/Sources/SurfacesShared/ArtGlow.swift`). Each holds the same worked examples in a
//! test. The strongest family of hues in the picture is averaged, quietened, and brought to one
//! level of light, so a bright picture never lights the page up and a grey one stays grey.

use std::cell::RefCell;
use std::collections::HashMap;

use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// Cache computed `--art:rgb(...)` values per image URL so revisiting a screen never re-reads
/// pixels through canvas.
const MAX_CACHED_GLOWS: usize = 64;

thread_local! {
    static GLOW_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// Return a previously computed glow style for `url`, if already cached.
#[must_use]
pub fn cached(url: &str) -> Option<String> {
    if url.is_empty() {
        return None;
    }
    GLOW_CACHE.with(|cache| cache.borrow().get(url).cloned())
}

/// The picture is read at this size: enough to tell its colours apart.
const WIDE: u32 = 32;
const HIGH: u32 = 18;
/// Relative luminance of the glow where it is strongest, read off the reference (`#463b34`).
const LIGHT: f64 = 0.045;
/// The strongest the colour may be, and the most a dark picture's colour is lifted.
const MOST_COLOUR: f64 = 0.35;
const MOST_LIFT: f64 = 3.0;
/// Under this much colour a picture is grey, and its plain average is used.
const GREY: f64 = 0.01;
const HUES: usize = 12;

fn to_light(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn from_light(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// The picture's main colour, from its pixels as four bytes each.
fn main_colour(pixels: &[u8]) -> Option<[f64; 3]> {
    let mut hues = [[0.0_f64; 4]; HUES];
    let mut sum = [0.0_f64; 3];
    let mut count = 0.0_f64;
    for pixel in pixels.as_chunks::<4>().0 {
        let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(|v| f64::from(v) / 255.0);
        count += 1.0;
        for (total, v) in sum.iter_mut().zip([r, g, b]) {
            *total += v;
        }
        let most = r.max(g).max(b);
        let colour = most - r.min(g).min(b);
        if colour <= 0.0 {
            continue;
        }
        let sixth = if most == r {
            ((g - b) / colour).rem_euclid(6.0)
        } else if most == g {
            (b - r) / colour + 2.0
        } else {
            (r - g) / colour + 4.0
        };
        // From 0 up to 12, and never negative: `sixth` is 0 or more and under 6.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hue = &mut hues[(sixth * 2.0) as usize % HUES];
        hue[0] += colour;
        for (total, v) in hue[1..].iter_mut().zip([r, g, b]) {
            *total += v * colour;
        }
    }
    if count == 0.0 {
        return None;
    }
    let first = hues[0];
    let best = hues
        .into_iter()
        .fold(first, |best, hue| if hue[0] > best[0] { hue } else { best });
    if best[0] / count < GREY {
        return Some(sum.map(|v| v / count));
    }
    Some([best[1], best[2], best[3]].map(|v| v / best[0]))
}

/// This colour, held to a quiet strength and to the glow's own light.
fn lit(colour: [f64; 3]) -> [u8; 3] {
    let most = colour[0].max(colour[1]).max(colour[2]);
    let least = colour[0].min(colour[1]).min(colour[2]);
    if most <= 0.0 {
        return [0; 3];
    }
    let strength = (most - least) / most;
    let keep = if strength > MOST_COLOUR {
        MOST_COLOUR / strength
    } else {
        1.0
    };
    // Scaled as light and not as the numbers of a colour, so the hue holds.
    let light = colour.map(|v| to_light(most - (most - v) * keep));
    let by = (LIGHT / (0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2])).min(MOST_LIFT);
    // Held between 0 and 255 by the clamp.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    light.map(|v| (from_light((v * by).clamp(0.0, 1.0)) * 255.0).round() as u8)
}

fn read(picture: &web_sys::HtmlImageElement) -> Option<String> {
    let key = {
        let current = picture.current_src();
        if current.is_empty() {
            picture.src()
        } else {
            current
        }
    };
    if let Some(hit) = cached(&key) {
        return Some(hit);
    }
    let canvas: web_sys::HtmlCanvasElement =
        document().create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(WIDE);
    canvas.set_height(HIGH);
    // Request a CPU-backed 2D context (`willReadFrequently: true`) so `getImageData` avoids
    // stalling the main thread on a GPU-to-CPU texture readback.
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &opts,
        &wasm_bindgen::JsValue::from_str("willReadFrequently"),
        &wasm_bindgen::JsValue::TRUE,
    );
    let paint: web_sys::CanvasRenderingContext2d = canvas
        .get_context_with_context_options("2d", &opts)
        .ok()
        .flatten()
        .or_else(|| canvas.get_context("2d").ok().flatten())?
        .dyn_into()
        .ok()?;
    paint
        .draw_image_with_html_image_element_and_dw_and_dh(
            picture,
            0.0,
            0.0,
            f64::from(WIDE),
            f64::from(HIGH),
        )
        .ok()?;
    // Refused where the picture's host lets no page read it; the page then keeps its own colour.
    let pixels = paint
        .get_image_data(0.0, 0.0, f64::from(WIDE), f64::from(HIGH))
        .ok()?
        .data();
    let [r, g, b] = lit(main_colour(&pixels)?);
    let style = format!("--art:rgb({r} {g} {b})");
    if !key.is_empty() {
        GLOW_CACHE.with(|cache| {
            let mut map = cache.borrow_mut();
            if map.len() >= MAX_CACHED_GLOWS {
                map.clear();
            }
            map.insert(key, style.clone());
        });
    }
    Some(style)
}

/// Compute the `--art:rgb(...)` glow custom property directly from an already-loaded image
/// element so the hero backdrop is never downloaded twice.
pub fn from_image(picture: &web_sys::HtmlImageElement) -> Option<String> {
    read(picture)
}

/// The light behind the top of a page, in the colours of this picture. Nothing until it is read.
#[component]
pub fn Glow(style: RwSignal<String>) -> impl IntoView {
    view! { <div class="hero-glow" aria-hidden="true" style=move || style.get()></div> }
}

#[cfg(test)]
mod tests {
    use super::{lit, main_colour};

    /// The same five the desktop painter and the Mac app are held to.
    #[test]
    fn every_picture_is_brought_to_one_quiet_light() {
        assert_eq!(lit([0.6, 0.4, 0.2]), [71, 57, 44]);
        assert_eq!(lit([0.1, 0.2, 0.8]), [54, 58, 86]);
        assert_eq!(lit([0.5, 0.5, 0.5]), [60, 60, 60]);
        assert_eq!(lit([0.05, 0.02, 0.01]), [28, 23, 21]);
        assert_eq!(lit([0.0, 0.0, 0.0]), [0, 0, 0]);
    }

    #[test]
    fn the_strongest_family_of_hues_wins_and_grey_stays_grey() {
        let mut pixels = [0_u8, 0, 255, 255].repeat(3);
        pixels.extend([200_u8, 200, 200, 255].repeat(9));
        assert_eq!(main_colour(&pixels), Some([0.0, 0.0, 1.0]));
        assert_eq!(
            main_colour(&[51, 51, 51, 255]).map(|c| c.map(|v| (v * 255.0).round())),
            Some([51.0; 3])
        );
        assert_eq!(main_colour(&[]), None);
    }
}
