//! Small pictures and letterings, opened.

use std::sync::OnceLock;

use crate::faces::{SEEN_HIGH, WIDE};

/// The longest side a file may say it has. What is asked for is a few hundred wide; a file that
/// says more is not what was asked for, and is not given the memory.
const SIDE_AT_MOST: usize = 2000;
/// How solid a dot must be to count as part of the lettering, of 255.
const SOLID: u8 = 115;
/// A dot fainter than this is not there: it only widens the box.
const FAINT: u8 = 16;

/// How much light a colour gives, 0 to 1, as the eye weighs it.
pub fn light(colour: [u8; 3]) -> f32 {
    static STRAIGHT: OnceLock<[f32; 256]> = OnceLock::new();
    let straight = STRAIGHT.get_or_init(|| {
        std::array::from_fn(|step| {
            let v = step as f32 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    let [r, g, b] = colour.map(|part| straight[usize::from(part)]);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// How far a colour is from grey, 0 to 1.
pub fn colourful(colour: [u8; 3]) -> f32 {
    let [r, g, b] = colour;
    f32::from(r.max(g).max(b) - r.min(g).min(b)) / 255.0
}

/// A picture as `WIDE` by `SEEN_HIGH` cells of its mean colours, which is all that is asked of it.
pub struct Picture(pub Vec<[u8; 3]>);

impl Picture {
    /// # Returns
    /// Nothing for a file that is no JPEG, or is smaller than the cells it is read into.
    #[must_use]
    pub fn read(file: &[u8]) -> Option<Self> {
        let options = zune_jpeg::zune_core::options::DecoderOptions::new_fast()
            .set_max_width(SIDE_AT_MOST)
            .set_max_height(SIDE_AT_MOST);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(file, options);
        let dots = decoder.decode().ok()?;
        let (wide, high) = decoder.dimensions()?;
        if wide < WIDE || high < SEEN_HIGH || dots.len() != wide * high * 3 {
            return None;
        }
        let mut cells = vec![[0u32; 4]; WIDE * SEEN_HIGH];
        let column: Vec<usize> = (0..wide).map(|x| x * WIDE / wide).collect();
        for (y, row) in dots.chunks_exact(wide * 3).enumerate() {
            let cells = &mut cells[y * SEEN_HIGH / high * WIDE..][..WIDE];
            for (dot, &x) in row.as_chunks::<3>().0.iter().zip(&column) {
                let cell = &mut cells[x];
                cell[0] += u32::from(dot[0]);
                cell[1] += u32::from(dot[1]);
                cell[2] += u32::from(dot[2]);
                cell[3] += 1;
            }
        }
        let mean = |cell: [u32; 4]| {
            let [r, g, b, many] = cell;
            [r, g, b].map(|sum| u8::try_from(sum / many.max(1)).unwrap_or(u8::MAX))
        };
        Some(Self(cells.into_iter().map(mean).collect()))
    }
}

/// The drawn name of a title, cut to its solid part.
pub struct Lettering {
    pub wide: usize,
    pub high: usize,
    /// Red, green, blue and how solid.
    pub dots: Vec<[u8; 4]>,
    /// Where the solid part is in the file: left, top, width and height as parts of the file's own.
    pub cut: [f32; 4],
    /// The width of the solid part for a height of one.
    pub shape: f32,
    /// One dark colour all over, which a white version stands in for well.
    pub dark: bool,
    /// How much the light differs inside it, and from its left to its right.
    pub spread: f32,
    pub drift: f32,
    /// How much of its box is filled.
    pub full: f32,
}

impl Lettering {
    /// # Returns
    /// Nothing for a file that is no PNG, is empty, or is so tall or so long that no card fits it.
    #[must_use]
    pub fn read(file: &[u8]) -> Option<Self> {
        let limits = png::Limits {
            bytes: SIDE_AT_MOST * SIDE_AT_MOST * 4,
        };
        let mut decoder = png::Decoder::new_with_limits(file, limits);
        decoder.set_transformations(
            png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
        );
        let mut reader = decoder.read_info().ok()?;
        if reader.info().width as usize > SIDE_AT_MOST
            || reader.info().height as usize > SIDE_AT_MOST
        {
            return None;
        }
        let mut bytes = vec![0; reader.output_buffer_size()];
        let about = reader.next_frame(&mut bytes).ok()?;
        bytes.truncate(about.buffer_size());
        let (wide, high) = (about.width as usize, about.height as usize);
        let dots: Vec<[u8; 4]> = match about.color_type {
            png::ColorType::Rgba => bytes.as_chunks::<4>().0.to_vec(),
            png::ColorType::GrayscaleAlpha => {
                let (two, _) = bytes.as_chunks::<2>();
                two.iter().map(|[v, a]| [*v, *v, *v, *a]).collect()
            }
            // With no clear part it is a picture of a name and not a name to put on a picture.
            _ => return None,
        };
        Self::cut_to_solid(wide, high, &dots)
    }

    fn cut_to_solid(wide: usize, high: usize, dots: &[[u8; 4]]) -> Option<Self> {
        let (mut left, mut right, mut top, mut foot) = (wide, 0, high, 0);
        for (at, dot) in dots.iter().enumerate() {
            if dot[3] > FAINT {
                let (x, y) = (at % wide, at / wide);
                left = left.min(x);
                right = right.max(x + 1);
                top = top.min(y);
                foot = foot.max(y + 1);
            }
        }
        if right <= left {
            return None;
        }
        let (w, h) = (right - left, foot - top);
        let shape = w as f32 / h as f32;
        if !(0.6..22.0).contains(&shape) {
            return None;
        }
        let inside: Vec<[u8; 4]> = dots
            .chunks_exact(wide)
            .take(foot)
            .skip(top)
            .flat_map(|row| &row[left..right])
            .copied()
            .collect();
        let mut of = Tone::default();
        let mut fifths = [Tone::default(); 5];
        let (mut colour, mut solid) = (0.0, 0.0);
        for (at, &[r, g, b, a]) in inside.iter().enumerate() {
            solid += f32::from(a) / 255.0;
            if a > SOLID {
                let v = light([r, g, b]);
                of.add(v);
                fifths[at % w * 5 / w].add(v);
                colour += colourful([r, g, b]);
            }
        }
        let spread = of.spread();
        let mut across = Tone::default();
        for fifth in fifths.iter().filter(|fifth| fifth.many > 5.0) {
            across.add(fifth.mean());
        }
        Some(Self {
            wide: w,
            high: h,
            cut: [
                left as f32 / wide as f32,
                top as f32 / high as f32,
                w as f32 / wide as f32,
                h as f32 / high as f32,
            ],
            shape,
            dark: of.mean() <= 0.12 && spread <= 0.06 && colour / of.many.max(1.0) <= 0.2,
            spread,
            drift: across.spread(),
            full: solid / (w * h) as f32,
            dots: inside,
        })
    }
}

/// A mean and how far things are from it.
#[derive(Clone, Copy, Default)]
pub struct Tone {
    many: f32,
    sum: f32,
    squares: f32,
}

impl Tone {
    pub fn add(&mut self, v: f32) {
        self.many += 1.0;
        self.sum += v;
        self.squares += v * v;
    }

    pub fn mean(self) -> f32 {
        self.sum / self.many.max(1.0)
    }

    pub fn spread(self) -> f32 {
        let mean = self.mean();
        (self.squares / self.many.max(1.0) - mean * mean)
            .max(0.0)
            .sqrt()
    }
}
