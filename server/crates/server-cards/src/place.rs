//! Where the drawn name of a title stands on its picture.
//!
//! Three things are chosen together, because moving a name about on one picture does not work: the
//! picture, the lettering and the place. Each choice has a cost, and the cheapest one wins. The
//! numbers were set by eye on 48 titles and looked at on 48 others.
//!
//! Everything is counted on a grid of 80 by 45 cells. Only whether the name can be read is counted
//! finer, and only for the places that can still win.

use crate::faces::{Face, SEEN_HIGH, WIDE, faces};
use crate::picture::{Lettering, Picture, Tone, colourful, light};

const W: usize = WIDE / 2;
const H: usize = SEEN_HIGH / 2;
/// The name keeps this many cells from every side.
const RIM: usize = 4;
/// Places looked at again for each picture, lettering and size.
const KEPT: usize = 5;
/// A place that costs this much covers a face.
const TOO_MUCH: f32 = 3.5;
/// How much of a card the name fills.
const AREAS: [f32; 2] = [0.07, 0.10];
/// What the picture costs for each one the voters like better.
const A_STEP_DOWN: f32 = 0.07;

/// The choice: which picture, which lettering, whether it is drawn in white, and the box of the
/// whole lettering file in thousandths of the picture: left, top, width and height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub picture: usize,
    pub lettering: usize,
    pub white: bool,
    pub at: [u32; 4],
}

/// What was seen in one picture.
pub struct Seen {
    /// The light of each of the finer cells.
    fine: Vec<f32>,
    /// What it costs to cover cells, added up from the top left, so any box is four lookups.
    cover: Vec<f32>,
    /// How good a picture it is.
    good: f32,
    /// How far across the thing it is about stands.
    middle: f32,
}

/// Add up a grid from its top left corner.
fn added_up(cells: &[f32]) -> Vec<f32> {
    let mut sums = vec![0.0; (W + 1) * (H + 1)];
    for y in 0..H {
        let mut row = 0.0;
        for x in 0..W {
            row += cells[y * W + x];
            sums[(y + 1) * (W + 1) + x + 1] = sums[y * (W + 1) + x + 1] + row;
        }
    }
    sums
}

fn mean(sums: &[f32], x: usize, y: usize, wide: usize, high: usize) -> f32 {
    let row = W + 1;
    let (top, foot) = (&sums[y * row..], &sums[(y + high) * row..]);
    (foot[x + wide] - top[x + wide] - foot[x] + top[x]) / (wide * high) as f32
}

/// Each cell becomes the mean of those one step around it, twice.
fn soften(cells: &mut [f32]) {
    for _ in 0..2 {
        let sums = added_up(cells);
        for (at, cell) in cells.iter_mut().enumerate() {
            let (x, y) = (at % W, at / W);
            let (left, top) = (x.saturating_sub(1), y.saturating_sub(1));
            let (right, foot) = ((x + 2).min(W), (y + 2).min(H));
            *cell = mean(&sums, left, top, right - left, foot - top);
        }
    }
}

/// The colours and the edges of a picture on the coarse grid.
struct Coarse {
    busy: Vec<f32>,
    /// Brightness, red against green, and both against blue.
    colours: Vec<[f32; 3]>,
}

impl Coarse {
    fn of(cells: &[[u8; 3]], grey: &[f32]) -> Self {
        let mut busy = vec![0.0; W * H];
        let mut colours = vec![[0.0; 3]; W * H];
        for (at, cell) in cells.iter().enumerate() {
            let (x, y) = (at % WIDE, at / WIDE);
            let across = grey[y * WIDE + (x + 1).min(WIDE - 1)] - grey[at - usize::from(x > 0)];
            let down =
                grey[(y + 1).min(SEEN_HIGH - 1) * WIDE + x] - grey[y.saturating_sub(1) * WIDE + x];
            let to = y / 2 * W + x / 2;
            busy[to] += (across.hypot(down) * 4.0).min(1.0) / 4.0;
            let [r, g, b] = cell.map(|part| (f32::from(part) / 255.0).sqrt());
            let parts = [(r + g + b) / 1.732, r - g, (r + g) / 2.0 - b];
            for (sum, part) in colours[to].iter_mut().zip(parts) {
                *sum += part / 4.0;
            }
        }
        Self { busy, colours }
    }

    /// What does not look like the rim of a picture is what it is about, and so is fine detail.
    fn subject(&self) -> Vec<f32> {
        let on_the_rim = |at: &usize| {
            let (x, y) = (at % W, at / W);
            y < 3 || !(3..W - 3).contains(&x)
        };
        let rim: [f32; 3] = std::array::from_fn(|part| {
            let mut values: Vec<f32> = (0..W * H)
                .filter(on_the_rim)
                .map(|at| self.colours[at][part])
                .collect();
            let half = values.len() / 2;
            *values.select_nth_unstable_by(half, f32::total_cmp).1
        });
        let mut detail = self.busy.clone();
        soften(&mut detail);
        let mut subject: Vec<f32> = self
            .colours
            .iter()
            .zip(&detail)
            .map(|(colour, detail)| {
                let away = colour.iter().zip(rim).map(|(a, b)| (a - b) * (a - b));
                (away.sum::<f32>().sqrt() / 0.45).min(1.0) * 0.5 + detail * 0.9
            })
            .collect();
        soften(&mut subject);
        let low = subject.iter().copied().fold(f32::MAX, f32::min);
        let high = subject.iter().copied().fold(0.0, f32::max);
        for v in &mut subject {
            *v = (*v - low) / (high - low).max(0.01);
        }
        subject
    }
}

/// Raise every cell of a box, given in parts of the picture, to at least this.
fn raise(cells: &mut [f32], across: [f32; 2], down: [f32; 2], to: f32) {
    let span = |[from, until]: [f32; 2], of: usize| {
        let cells = of as f32;
        let last = (until.clamp(0.0, 1.0) * cells).ceil() as usize;
        (from.max(0.0) * cells) as usize..last.min(of)
    };
    for y in span(down, H) {
        for x in span(across, W) {
            let cell = &mut cells[y * W + x];
            *cell = cell.max(to);
        }
    }
}

impl Seen {
    /// Look at a picture that is this many places down the voters' list.
    #[must_use]
    pub fn of(picture: &Picture, down_the_list: usize) -> Self {
        let Picture(cells) = picture;
        // A face too small to matter may be covered.
        let mut people = faces(cells);
        people.retain(|face| face.high > 0.05);
        Self::with(cells, &people, down_the_list)
    }

    fn with(cells: &[[u8; 3]], people: &[Face], down_the_list: usize) -> Self {
        let fine: Vec<f32> = cells.iter().map(|cell| light(*cell)).collect();
        let grey: Vec<f32> = cells
            .iter()
            .map(|cell| {
                let [r, g, b] = cell.map(f32::from);
                (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
            })
            .collect();
        let coarse = Coarse::of(cells, &grey);
        let subject = coarse.subject();
        // Where the eye goes: the subject, and above all a face.
        let mut eye: Vec<f32> = subject.iter().map(|v| v * 0.7).collect();
        let mut person = vec![0.0; W * H];
        for face in people {
            let Face {
                left: x,
                top: y,
                wide: w,
                high: h,
            } = *face;
            // The body is a guess from the face.
            let body = [x - w * 0.8, x + w * 1.8];
            raise(&mut person, body, [y + h * 1.2, y + h * 6.0], 1.0);
            let head = [x - w * 0.25, x + w * 1.25];
            raise(&mut person, head, [y - h * 0.6, y + h * 1.35], 60.0);
            let away = |at: usize, middle: f32, size: f32, of: usize| {
                let of = of as f32;
                (at as f32 + 0.5 - middle * of) / (size * of * 1.1 + 2.0)
            };
            for (at, cell) in eye.iter_mut().enumerate() {
                let across = away(at % W, x + w / 2.0, w, W);
                let down = away(at / W, y + h / 2.0, h, H);
                let far = across * across + down * down;
                if far < 4.0 {
                    *cell = cell.max((-far).exp());
                }
            }
        }
        let drawn: Vec<f32> = eye
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0.5)
            .map(|(at, _)| (at % W) as f32)
            .collect();
        let cover: Vec<f32> = (0..W * H)
            .map(|at| 2.2 * person[at] + 0.9 * eye[at] + 0.5 * subject[at] + 1.7 * coarse.busy[at])
            .collect();
        let about = subject.iter().sum::<f32>() / subject.len() as f32;
        Self {
            cover: added_up(&cover),
            good: how_good(cells, &grey, people, about) - A_STEP_DOWN * down_the_list.min(8) as f32,
            middle: drawn.iter().sum::<f32>() / drawn.len().max(1) as f32 / W as f32,
            fine,
        }
    }
}

/// Whether a picture is worth a card: people of a good size, colour and depth, and not too dark.
fn how_good(cells: &[[u8; 3]], grey: &[f32], people: &[Face], about: f32) -> f32 {
    let largest = people.iter().map(|face| face.high).fold(0.0, f32::max);
    let cut_off = people
        .iter()
        .any(|face| face.high > 0.12 && face.top < 0.005);
    let mut good = if people.is_empty() {
        0.12 * (about / 0.2).min(1.0)
    } else {
        0.45 * (largest / 0.22).min(1.0)
    };
    good -= 0.05 * (people.len() as f32 - 4.0).max(0.0);
    good -= 0.4 * (largest - 0.5).max(0.0);
    if cut_off {
        good -= 0.12;
    }
    let colour = cells.iter().map(|cell| colourful(*cell)).sum::<f32>() / cells.len() as f32;
    let mut tone = Tone::default();
    for v in grey {
        tone.add(*v);
    }
    let (bright, depth) = (tone.mean(), tone.spread());
    good += 0.25 * colour.min(0.35) / 0.35 + 0.20 * depth.min(0.22) / 0.22;
    good -= 0.35 * (0.16 - bright).max(0.0) / 0.16;
    // Grey and flat at once, or nearly black.
    good -= 4.0 * (0.13 - colour).max(0.0) / 0.13 * (0.2 - depth).max(0.0) / 0.2;
    good - 0.6 * (0.22 - bright).max(0.0) / 0.22
}

/// A lettering at one size on the grid: the light of each finer cell, and whether it is solid.
struct Stamp {
    lettering: usize,
    /// Cells across and down.
    across: usize,
    down: usize,
    /// The same, exactly, as parts of the picture.
    wide: f32,
    high: f32,
    ink: Vec<(f32, bool)>,
    /// What it costs wherever it stands.
    cost: f32,
    dark: bool,
    /// Of one tone, so white all over it is still the same lettering. One of several tones would
    /// turn into a blob.
    plain: bool,
}

impl Stamp {
    fn new(number: usize, lettering: &Lettering, area: f32) -> Option<Self> {
        let shape = lettering.shape * H as f32 / W as f32;
        let wide = (area * shape).sqrt().min(0.56).min(0.42 * shape);
        let high = wide / shape;
        let across = ((wide * W as f32).round() as usize).max(3);
        let down = ((high * H as f32).round() as usize).max(2);
        if across + 2 * RIM > W || down + 2 * RIM > H {
            return None;
        }
        let mut cost = 0.03 * number as f32 + 0.05 * (0.11 - area) / 0.03;
        // Light and dark at once, from one side to the other, or hair thin: hard to read anywhere.
        cost += 1.2 * (lettering.spread - 0.22).max(0.0);
        cost += 2.5 * (lettering.drift - 0.08).max(0.0);
        cost += 1.2 * (0.22 - lettering.full).max(0.0);
        Some(Self {
            lettering: number,
            across,
            down,
            wide,
            high,
            ink: ink(lettering, across * 2, down * 2),
            cost,
            dark: lettering.dark,
            plain: lettering.spread <= 0.10,
        })
    }
}

/// The lettering made as small as it will be seen here.
fn ink(from: &Lettering, across: usize, down: usize) -> Vec<(f32, bool)> {
    let span = |at: usize, of: usize, size: usize| at * size / of..((at + 1) * size).div_ceil(of);
    let mut ink = Vec::with_capacity(across * down);
    for y in 0..down {
        for x in 0..across {
            let (mut shine, mut solid, mut many) = (0.0, 0u32, 0u32);
            for row in span(y, down, from.high) {
                for &[r, g, b, a] in &from.dots[row * from.wide..][span(x, across, from.wide)] {
                    many += 1;
                    if a > 0 {
                        solid += u32::from(a);
                        shine += light([r, g, b]) * f32::from(a);
                    }
                }
            }
            ink.push((shine / solid.max(1) as f32, solid > 110 * many));
        }
    }
    ink
}

/// A place before anything is known of how well the name reads there.
#[derive(Clone, Copy)]
struct Spot {
    cost: f32,
    seen: usize,
    stamp: usize,
    x: usize,
    y: usize,
}

fn spots(number: usize, seen: &Seen, stamps: &[Stamp]) -> Vec<Spot> {
    let mut out = Vec::with_capacity(stamps.len() * KEPT);
    for (stamp, of) in stamps.iter().enumerate() {
        let (last_x, last_y) = (W - RIM - of.across, H - RIM - of.down);
        let mut best = [(f32::MAX, 0, 0); KEPT];
        for y in (RIM..last_y).step_by(2).chain([last_y]) {
            // Near the top it hides behind what a screen draws there.
            let middle = (y as f32 + of.down as f32 / 2.0) / H as f32;
            let top = 0.14 * (0.42 - middle).max(0.0) / 0.42;
            for x in (RIM..last_x).step_by(2).chain([last_x]) {
                let middle = (x as f32 + of.across as f32 / 2.0) / W as f32;
                // On the line of a side, or else in the very middle.
                let line = if x == RIM || x == last_x {
                    0.0
                } else if (middle - 0.5).abs() < 0.02 {
                    0.03
                } else {
                    0.1
                };
                let away = (middle - seen.middle).abs().min(0.5);
                let cost = mean(&seen.cover, x, y, of.across, of.down) + top + line - 0.1 * away;
                if cost < best[KEPT - 1].0 {
                    let to = best.partition_point(|(other, ..)| *other <= cost);
                    best[to..].rotate_right(1);
                    best[to] = (cost, x, y);
                }
            }
        }
        out.extend(
            best.iter()
                .filter(|(cost, ..)| *cost < TOO_MUCH)
                .map(|&(cost, x, y)| Spot {
                    cost: cost + of.cost - seen.good,
                    seen: number,
                    stamp,
                    x,
                    y,
                }),
        );
    }
    out
}

/// How well the name stands out, as a contrast of 1 to 21, in the worst of its eight parts.
fn stands_out(stamp: &Stamp, seen: &Seen, spot: Spot, white: bool) -> f32 {
    let (across, down) = (stamp.across * 2, stamp.down * 2);
    let mut worst = f32::MAX;
    let mut part = Vec::with_capacity(across * down / 6);
    for number in 0..8 {
        let (left, top) = (number % 4 * across / 4, number / 4 * down / 2);
        part.clear();
        for y in top..top + down / 2 {
            let ink = &stamp.ink[y * across..][left..left + across / 4];
            let under = &seen.fine[(spot.y * 2 + y) * WIDE + spot.x * 2..][left..];
            for ((shine, solid), under) in ink.iter().zip(under) {
                if *solid {
                    let shine = if white { 1.0 } else { *shine };
                    part.push((shine.max(*under) + 0.05) / (shine.min(*under) + 0.05));
                }
            }
        }
        if part.len() > 3 {
            let half = part.len() / 2;
            worst = worst.min(*part.select_nth_unstable_by(half, f32::total_cmp).1);
        }
    }
    if worst == f32::MAX { 1.0 } else { worst }
}

fn hard_to_read(contrast: f32) -> f32 {
    0.2 * (5.5 - contrast).max(0.0) + 0.5 * (3.0 - contrast).max(0.0) + (2.0 - contrast).max(0.0)
}

/// Choose the picture, the lettering and the place. The pictures stand in the order of the voters,
/// and each says its number there; the letterings say theirs by where they stand.
#[must_use]
pub fn place(pictures: &[(usize, Seen)], letterings: &[Option<Lettering>]) -> Option<Place> {
    let stamps: Vec<Stamp> = letterings
        .iter()
        .enumerate()
        .filter_map(|(number, one)| Some((number, one.as_ref()?)))
        .flat_map(|(number, one)| {
            AREAS
                .iter()
                .filter_map(move |a| Stamp::new(number, one, *a))
        })
        .collect();
    let mut spots: Vec<Spot> = pictures
        .iter()
        .enumerate()
        .flat_map(|(number, (_, seen))| spots(number, seen, &stamps))
        .collect();
    spots.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    let mut best: Option<(f32, Spot, bool)> = None;
    let beaten = |best: &Option<(f32, Spot, bool)>, cost| best.is_some_and(|b| b.0 <= cost);
    for spot in spots {
        // Reading badly only adds to a cost, so nothing further down can win.
        if beaten(&best, spot.cost) {
            break;
        }
        let stamp = &stamps[spot.stamp];
        for white in [false, true] {
            let fee = match (white, stamp.dark) {
                (false, _) => 0.0,
                (true, true) => 0.05,
                (true, false) => 0.30,
            };
            if (white && !stamp.plain) || beaten(&best, spot.cost + fee) {
                continue;
            }
            let contrast = stands_out(stamp, &pictures[spot.seen].1, spot, white);
            let cost = spot.cost + fee + hard_to_read(contrast);
            if !beaten(&best, cost) {
                best = Some((cost, spot, white));
            }
        }
    }
    let (_, spot, white) = best?;
    let stamp = &stamps[spot.stamp];
    let lettering = letterings[stamp.lettering].as_ref()?;
    Some(Place {
        picture: pictures[spot.seen].0,
        lettering: stamp.lettering,
        white,
        at: whole_file(stamp, spot, lettering.cut),
    })
}

/// The box of the whole lettering file, clear rim and all, so its solid part falls on the spot.
fn whole_file(stamp: &Stamp, spot: Spot, cut: [f32; 4]) -> [u32; 4] {
    let (wide, high) = (stamp.wide / cut[2], stamp.high / cut[3]);
    let left = spot.x as f32 / W as f32 - cut[0] * wide;
    let top = spot.y as f32 / H as f32 - cut[1] * high;
    // A clear rim may hang over the top or the left side, where the wire has no numbers.
    [left, top, wide, high].map(|part| (part.max(0.0) * 1000.0).round() as u32)
}
