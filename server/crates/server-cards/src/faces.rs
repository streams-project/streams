//! Where the faces are in a small picture.
//!
//! This is YuNet, the small face finder OpenCV ships (MIT, `model/LICENSE`), with its steps written
//! out: it has only five kinds, so no library that runs any net is needed for it. Its weights are
//! `model/faces.bin`, which `model/make_faces.py` writes.

use std::sync::OnceLock;

/// The picture is read at this size. The last rows stay black: the net halves both sides five
/// times, and 90 is not a multiple of 32.
pub const WIDE: usize = 160;
pub const HIGH: usize = 96;
/// The rows that hold the picture.
pub const SEEN_HIGH: usize = 90;

/// What the net must be this sure of.
const SURE: f32 = 0.6;
/// Two finds that share this much of their area are one face.
const SAME: f32 = 0.3;

static WEIGHTS: &[u8] = include_bytes!("../model/faces.bin");

/// A face as parts of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub left: f32,
    pub top: f32,
    pub wide: f32,
    pub high: f32,
}

#[derive(Clone)]
struct Planes {
    many: usize,
    high: usize,
    wide: usize,
    v: Vec<f32>,
}

impl Planes {
    fn new(many: usize, high: usize, wide: usize) -> Self {
        Self {
            many,
            high,
            wide,
            v: vec![0.0; many * high * wide],
        }
    }

    fn each(&self) -> std::slice::ChunksExact<'_, f32> {
        self.v.chunks_exact(self.high * self.wide)
    }

    fn cut(mut self) -> Self {
        for v in &mut self.v {
            *v = v.max(0.0);
        }
        self
    }
}

/// The weights of the steps, taken in the order they run.
struct Steps<'a>(&'a [f32]);

impl<'a> Steps<'a> {
    fn take(&mut self, many: usize) -> &'a [f32] {
        let (now, rest) = self.0.split_at(many);
        self.0 = rest;
        now
    }

    /// Every new plane is a mix of all the old ones.
    fn mix(&mut self, from: &Planes, many: usize) -> Planes {
        let weights = self.take(many * from.many);
        let base = self.take(many);
        let size = from.high * from.wide;
        let mut to = Planes::new(many, from.high, from.wide);
        for ((out, weights), base) in
            to.v.chunks_exact_mut(size)
                .zip(weights.chunks_exact(from.many))
                .zip(base)
        {
            out.fill(*base);
            // Four at a time: the sum stays in a register instead of going to memory each time.
            let (fours, rest) = weights.as_chunks::<4>();
            for (of, four) in from.v.chunks_exact(size * 4).zip(fours) {
                let (a, of) = of.split_at(size);
                let (b, of) = of.split_at(size);
                let (c, d) = of.split_at(size);
                for ((((o, a), b), c), d) in out.iter_mut().zip(a).zip(b).zip(c).zip(d) {
                    *o += a * four[0] + b * four[1] + c * four[2] + d * four[3];
                }
            }
            for (of, weight) in from.each().skip(fours.len() * 4).zip(rest) {
                for (o, v) in out.iter_mut().zip(of) {
                    *o += v * weight;
                }
            }
        }
        to
    }

    /// Every plane looks at the eight cells around each of its own.
    fn look(&mut self, from: &Planes) -> Planes {
        let weights = self.take(from.many * 9);
        let base = self.take(from.many);
        let (high, wide) = (from.high, from.wide);
        let mut to = Planes::new(from.many, high, wide);
        let mut edged = vec![0.0; (high + 2) * (wide + 2)];
        for (((out, of), k), base) in
            to.v.chunks_exact_mut(high * wide)
                .zip(from.each())
                .zip(weights.as_chunks::<9>().0)
                .zip(base)
        {
            edge(&mut edged, of, wide);
            for (y, out) in out.chunks_exact_mut(wide).enumerate() {
                let row = |n: usize| &edged[(y + n) * (wide + 2)..][..wide + 2];
                let (a, b, c) = (row(0), row(1), row(2));
                for (((o, a), b), c) in out
                    .iter_mut()
                    .zip(a.windows(3))
                    .zip(b.windows(3))
                    .zip(c.windows(3))
                {
                    *o = base
                        + a[0] * k[0]
                        + a[1] * k[1]
                        + a[2] * k[2]
                        + b[0] * k[3]
                        + b[1] * k[4]
                        + b[2] * k[5]
                        + c[0] * k[6]
                        + c[1] * k[7]
                        + c[2] * k[8];
                }
            }
        }
        to
    }

    /// The first step: 16 planes of half the size from the three colours.
    fn open(&mut self, from: &Planes) -> Planes {
        const MANY: usize = 16;
        let weights = self.take(MANY * from.many * 9);
        let base = self.take(MANY);
        let (high, wide) = (from.high.div_ceil(2), from.wide.div_ceil(2));
        let edged: Vec<Vec<f32>> = from
            .each()
            .map(|of| {
                let mut edged = vec![0.0; (from.high + 2) * (from.wide + 2)];
                edge(&mut edged, of, from.wide);
                edged
            })
            .collect();
        let mut to = Planes::new(MANY, high, wide);
        for ((out, weights), base) in
            to.v.chunks_exact_mut(high * wide)
                .zip(weights.chunks_exact(from.many * 9))
                .zip(base)
        {
            out.fill(*base);
            for (of, k) in edged.iter().zip(weights.as_chunks::<9>().0) {
                for (y, out) in out.chunks_exact_mut(wide).enumerate() {
                    for (row, k) in k.as_chunks::<3>().0.iter().enumerate() {
                        let of = &of[(y * 2 + row) * (from.wide + 2)..][..from.wide + 2];
                        for (o, v) in out.iter_mut().zip(of.windows(3).step_by(2)) {
                            *o += v[0] * k[0] + v[1] * k[1] + v[2] * k[2];
                        }
                    }
                }
            }
        }
        to
    }

    fn mix_and_look(&mut self, from: &Planes, many: usize) -> Planes {
        let mixed = self.mix(from, many);
        self.look(&mixed)
    }

    fn pair(&mut self, from: &Planes, many: usize) -> Planes {
        let first = self.mix_and_look(from, from.many).cut();
        self.mix_and_look(&first, many).cut()
    }
}

/// Copy a plane into a larger one with a rim of zeros, which stays as it was.
fn edge(edged: &mut [f32], of: &[f32], wide: usize) {
    for (into, row) in edged
        .chunks_exact_mut(wide + 2)
        .skip(1)
        .zip(of.chunks_exact(wide))
    {
        into[1..=wide].copy_from_slice(row);
    }
}

/// Half the size, the largest of each four.
fn halve(from: &Planes) -> Planes {
    let (high, wide) = (from.high / 2, from.wide / 2);
    let mut to = Planes::new(from.many, high, wide);
    for (out, of) in to.v.chunks_exact_mut(high * wide).zip(from.each()) {
        for (out, two) in out
            .chunks_exact_mut(wide)
            .zip(of.chunks_exact(from.wide * 2))
        {
            let (a, b) = two.split_at(from.wide);
            for ((o, a), b) in out
                .iter_mut()
                .zip(a.as_chunks::<2>().0)
                .zip(b.as_chunks::<2>().0)
            {
                *o = a[0].max(a[1]).max(b[0]).max(b[1]);
            }
        }
    }
    to
}

/// Add the planes of the next coarser size, each cell to the four it covers.
fn add_coarser(mut to: Planes, from: &Planes) -> Planes {
    let wide = to.wide;
    let size = to.high * wide;
    for (out, of) in to.v.chunks_exact_mut(size).zip(from.each()) {
        for (out, of) in out
            .chunks_exact_mut(wide * 2)
            .zip(of.chunks_exact(from.wide))
        {
            for out in out.chunks_exact_mut(wide) {
                for (two, v) in out.as_chunks_mut::<2>().0.iter_mut().zip(of) {
                    two[0] += v;
                    two[1] += v;
                }
            }
        }
    }
    to
}

/// What the net says at one size: whether, whether, and the box, for each cell.
struct Said {
    step: usize,
    kind: Planes,
    thing: Planes,
    shape: Planes,
}

fn run(colours: &Planes) -> [Said; 3] {
    static READ: OnceLock<Vec<f32>> = OnceLock::new();
    let all = READ.get_or_init(|| {
        let (numbers, _) = WEIGHTS.as_chunks::<4>();
        numbers
            .iter()
            .map(|four| f32::from_le_bytes(*four))
            .collect()
    });
    let mut steps = Steps(all);
    let first = steps.open(colours).cut();
    let first = steps.mix_and_look(&first, 16).cut();
    let small = steps.pair(&halve(&first), 32);
    let small = steps.pair(&small, 64);
    let fine = steps.pair(&halve(&small), 64);
    let middle = steps.pair(&halve(&fine), 64);
    let coarse = steps.pair(&halve(&middle), 64);
    let coarse = steps.mix_and_look(&coarse, 64).cut();
    let middle = steps.mix_and_look(&add_coarser(middle, &coarse), 64).cut();
    let fine = steps.mix_and_look(&add_coarser(fine, &middle), 64).cut();
    let sizes = [fine, middle, coarse];
    let kind = sizes.each_ref().map(|from| steps.mix_and_look(from, 1));
    let shape = sizes.each_ref().map(|from| steps.mix_and_look(from, 4));
    let thing = sizes.each_ref().map(|from| steps.mix_and_look(from, 1));
    debug_assert!(steps.0.is_empty(), "every weight has its step");
    let [k0, k1, k2] = kind;
    let [s0, s1, s2] = shape;
    let [t0, t1, t2] = thing;
    let said = |step, kind, thing, shape| Said {
        step,
        kind,
        thing,
        shape,
    };
    [
        said(8, k0, t0, s0),
        said(16, k1, t1, s1),
        said(32, k2, t2, s2),
    ]
}

fn sigmoid(v: f32) -> f32 {
    1.0 / (1.0 + (-v).exp())
}

/// The faces in a picture given as `WIDE` by `SEEN_HIGH` cells of red, green and blue.
#[must_use]
pub fn faces(cells: &[[u8; 3]]) -> Vec<Face> {
    let mut colours = Planes::new(3, HIGH, WIDE);
    for (colour, plane) in colours
        .v
        .as_chunks_mut::<{ HIGH * WIDE }>()
        .0
        .iter_mut()
        .enumerate()
    {
        // The net was taught blue first.
        for (to, cell) in plane.iter_mut().zip(cells.iter().take(WIDE * SEEN_HIGH)) {
            *to = f32::from(cell[2 - colour]);
        }
    }
    let mut found: Vec<(f32, Face)> = Vec::new();
    for said in run(&colours) {
        let size = said.kind.v.len();
        let step = said.step as f32;
        for (at, (kind, thing)) in said.kind.v.iter().zip(&said.thing.v).enumerate() {
            let sure = (sigmoid(*kind) * sigmoid(*thing)).sqrt();
            if sure < SURE {
                continue;
            }
            let shape = |part: usize| said.shape.v[part * size + at];
            let middle_x = ((at % said.kind.wide) as f32 + shape(0)) * step;
            let middle_y = ((at / said.kind.wide) as f32 + shape(1)) * step;
            let (wide, high) = (shape(2).exp() * step, shape(3).exp() * step);
            found.push((
                sure,
                Face {
                    left: (middle_x - wide / 2.0) / WIDE as f32,
                    top: (middle_y - high / 2.0) / SEEN_HIGH as f32,
                    wide: wide / WIDE as f32,
                    high: high / SEEN_HIGH as f32,
                },
            ));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept: Vec<Face> = Vec::new();
    for (_, face) in found {
        if kept.iter().all(|other| shared(*other, face) <= SAME) {
            kept.push(face);
        }
    }
    kept
}

fn shared(a: Face, b: Face) -> f32 {
    let wide = (a.left + a.wide).min(b.left + b.wide) - a.left.max(b.left);
    let high = (a.top + a.high).min(b.top + b.high) - a.top.max(b.top);
    let both = wide.max(0.0) * high.max(0.0);
    both / (a.wide * a.high + b.wide * b.high - both).max(f32::MIN_POSITIVE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What ONNX Runtime answers for the same made up picture; `model/make_faces.py` prints it.
    /// Each row is the first, the middle and the last number.
    #[test]
    fn every_step_answers_what_the_net_it_was_taken_from_answers() {
        let mut colours = Planes::new(3, HIGH, WIDE);
        for (at, v) in colours.v.iter_mut().enumerate() {
            *v = ((at * 7919 + at / 160 * 31) % 256) as f32;
        }
        let [fine, middle, coarse] = run(&colours);
        let ends = |v: &[f32]| [v[0], v[v.len() / 2], v[v.len() - 1]].map(sigmoid);
        // The boxes are asked for cell by cell, here part by part.
        let boxes = |p: &Planes| {
            let size = p.high * p.wide;
            [p.v[0], p.v[size / 2], p.v[4 * size - 1]]
        };
        for (said, want) in [
            (ends(&fine.kind.v), [0.56642, 0.602_465, 0.52801]),
            (ends(&fine.thing.v), [0.000_001, 0.000_001, 0.000_014]),
            (boxes(&fine.shape), [0.476_421, 0.194_451, 1.013_901]),
            (ends(&middle.kind.v), [0.535_945, 0.469_024, 0.459_724]),
            (boxes(&middle.shape), [0.511_745, 0.42466, -0.071_429]),
            (ends(&coarse.kind.v), [0.541_524, 0.533_919, 0.555_569]),
            (ends(&coarse.thing.v), [0.000_033, 0.000_143, 0.000_804]),
        ] {
            for (said, want) in said.iter().zip(want) {
                assert!((said - want).abs() < 2e-4, "{said} is not {want}");
            }
        }
    }

    #[test]
    fn an_empty_picture_has_no_face() {
        assert!(faces(&vec![[90, 90, 90]; WIDE * SEEN_HIGH]).is_empty());
    }

    #[test]
    fn two_finds_of_one_face_share_most_of_it() {
        let a = Face {
            left: 0.1,
            top: 0.1,
            wide: 0.2,
            high: 0.2,
        };
        assert!((shared(a, a) - 1.0).abs() < 1e-5);
        assert!(shared(a, Face { left: 0.5, ..a }).abs() < 1e-6);
    }
}
