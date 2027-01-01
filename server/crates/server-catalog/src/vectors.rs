//! Vectors in memory as f16: one flat buffer, a key per row, and cosine helpers. The width comes
//! from the manifest, so no embedding size is built in.

use crate::det::HashMap;
use anyhow::{Result, bail};
use half::f16;
use half::slice::HalfFloatSliceExt as _;
use rayon::prelude::*;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use tracing::info;

/// All vectors of a data set. One copy only.
pub struct VectorStore {
    /// Flat f16 buffer: row i starts at i * dims.
    pub data: Vec<f16>,
    /// Item keys parallel to the rows.
    pub ids: Vec<u32>,
    id_to_idx: HashMap<u32, usize>,
    pub n_vecs: usize,
    /// Values per row.
    pub dims: usize,
    /// Empty for a set too large to scan.
    packed: Option<Packed>,
}

/// The most rows a scan of everything is the quicker way for, whatever the number asked for.
const MOST_SCANNED: usize = 100_000;
/// Rows a scan reads for the work the index does for each neighbour it is asked for (measured).
const ROWS_PER_NEIGHBOUR: usize = 40;
/// What 1 becomes in a packed value. Both vectors are one long at most, so by Cauchy and Schwarz no
/// sum of products, nor any part of one, passes this squared: a quarter of what 32 bits hold.
const ONE: f32 = 32_767.0;
/// A little over one: what a unit vector may measure after its values were rounded to 16 bits.
const UNIT: f32 = 1.01;

/// The rows once more as whole numbers of one scale, to find which are near without unpacking any.
struct Packed {
    values: Vec<i16>,
    /// The rows that are no placeholder.
    held: Vec<bool>,
    /// No row was moved further than this by the rounding.
    moved: f32,
}

/// How far rounding moves a vector.
fn moved(values: &[f32]) -> f32 {
    let off = |x: &f32| (x - f32::from(packed(*x)) / ONE).powi(2);
    values.iter().map(off).sum::<f32>().sqrt()
}

fn packed(value: f32) -> i16 {
    (value * ONE).round() as i16
}

impl Packed {
    /// None when a row is longer than one, which these sums have no room for.
    fn of(rows: &[f16], dims: usize) -> Option<Self> {
        let dims = dims.max(1);
        let mut values = Vec::with_capacity(rows.len());
        let mut held = Vec::with_capacity(rows.len() / dims);
        let mut unpacked = vec![0.0; dims];
        let mut furthest = 0.0_f32;
        for row in rows.chunks_exact(dims) {
            row.convert_to_f32_slice(&mut unpacked);
            let long = unpacked.iter().map(|x| x * x).sum::<f32>();
            if long > UNIT || unpacked.iter().any(|x| x.abs() > 1.0) {
                return None;
            }
            values.extend(unpacked.iter().map(|x| packed(*x)));
            furthest = furthest.max(moved(&unpacked));
            held.push(unpacked.iter().any(|x| *x != 0.0));
        }
        Some(Self {
            values,
            held,
            moved: furthest,
        })
    }
}

/// The sum of the products. By position and 32 at a time: written with iterators the compiler
/// calls a function for every few values, and this is the loop every search spends its time in.
fn packed_dot(row: &[i16], asked: &[i16]) -> i32 {
    const TOGETHER: usize = 32;
    let (row, row_rest) = row.as_chunks::<TOGETHER>();
    let (asked, asked_rest) = asked.as_chunks::<TOGETHER>();
    let mut sum = 0;
    for (x, y) in row.iter().zip(asked) {
        let mut part = 0;
        for at in 0..TOGETHER {
            part += i32::from(x[at]) * i32::from(y[at]);
        }
        sum += part;
    }
    for (x, y) in row_rest.iter().zip(asked_rest) {
        sum += i32::from(*x) * i32::from(*y);
    }
    sum
}

/// A vector to compare rows with, packed as they are.
pub struct Asked<'v> {
    store: &'v VectorStore,
    exact: &'v [f32],
    /// The rows it is compared with and its own values, or none where only the exact way is there.
    short: Option<(&'v Packed, Vec<i16>)>,
    /// What one step of a packed sum is worth.
    step: f32,
    /// Further than a packed likeness is ever from the exact one.
    doubt: f32,
}

impl Asked<'_> {
    /// How far [`Asked::about`] may be from [`Asked::exactly`].
    #[must_use]
    pub const fn doubt(&self) -> f32 {
        self.doubt
    }

    /// The likeness of a row, right to within the doubt.
    #[must_use]
    pub fn about(&self, row: usize) -> f32 {
        let dims = self.store.dims;
        match &self.short {
            Some((rows, asked)) => {
                let row = &rows.values[row * dims..(row + 1) * dims];
                packed_dot(row, asked) as f32 * self.step
            }
            None => self.exactly(row),
        }
    }

    /// [`VectorStore::likeness`].
    #[must_use]
    pub fn exactly(&self, row: usize) -> f32 {
        self.store.likeness(self.exact, row)
    }
}

impl VectorStore {
    /// Load a raw f16 file of `dims` values per row, with a file of one u32 LE key per row.
    ///
    /// # Errors
    /// A file cannot be read, or the sizes do not fit each other.
    pub fn load(vectors: &Path, keys: &Path, dims: usize) -> Result<Arc<Self>> {
        let ids = le_u32s(&std::fs::read(keys)?);
        let n = ids.len();
        let size = std::fs::metadata(vectors)?.len();
        if n == 0 || dims == 0 || size != (n * dims * 2) as u64 {
            bail!(
                "{} holds {size} bytes, expected {n} keys x {dims} dimensions x 2 bytes",
                vectors.display()
            );
        }
        let data = read_f16s(vectors, n * dims)?;
        Ok(Arc::new(Self::from_parts(data, ids, dims)))
    }

    /// Build a store from rows already in memory.
    #[must_use]
    pub fn from_parts(data: Vec<f16>, ids: Vec<u32>, dims: usize) -> Self {
        let n = ids.len();
        let id_to_idx: HashMap<u32, usize> =
            ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        info!(
            "Vectors loaded: {n} x {dims} dims (f16, {} MB)",
            data.len() * 2 / 1_048_576
        );
        let packed = (n <= MOST_SCANNED)
            .then(|| Packed::of(&data, dims))
            .flatten();
        Self {
            data,
            ids,
            id_to_idx,
            n_vecs: n,
            dims,
            packed,
        }
    }

    /// True when a scan finds `k` neighbours for no more work than the index.
    #[must_use]
    pub fn scan_is_quicker(&self, k: usize) -> bool {
        self.packed.is_some() && self.n_vecs <= k.saturating_mul(ROWS_PER_NEIGHBOUR)
    }

    /// This vector, ready to be compared with many rows.
    #[must_use]
    pub fn asked<'v>(&'v self, query: &'v [f32]) -> Asked<'v> {
        let long = query.iter().map(|x| x * x).sum::<f32>().sqrt();
        let rows = self.packed.as_ref();
        let rows = rows.filter(|_| query.len() == self.dims && long > 0.0 && long.is_finite());
        let unit: Vec<f32> = query.iter().map(|x| x / long).collect();
        // By Cauchy and Schwarz a sum of products changes by no more than one vector was moved
        // times the length of the other, for each of the two. The rest is for adding up in single
        // precision.
        let doubt = rows.map_or(0.0, |rows| {
            let summing = self.dims as f32 * f32::EPSILON;
            long * (UNIT * UNIT * (rows.moved + moved(&unit)) + summing)
        });
        Asked {
            store: self,
            exact: query,
            short: rows.map(|rows| (rows, unit.iter().map(|x| packed(*x)).collect())),
            step: long / (ONE * ONE),
            doubt,
        }
    }

    /// The rows nearest to `query` by a scan of every row, each with about its likeness (see
    /// [`Asked::about`]). For each number in `depths`, which rise, the first so many are exactly
    /// the nearest so many, in no order that means anything. The last number is how many there
    /// are. None for a set too large to scan or a query of another width.
    #[must_use]
    pub fn scan(&self, query: &[f32], depths: &[usize]) -> Option<Vec<(u32, f32)>> {
        let rows = self.packed.as_ref()?;
        if query.len() != self.dims {
            return None;
        }
        let asked = self.asked(query);
        let mut found: Vec<(u32, f32)> = (0u32..)
            .zip(&rows.held)
            .filter(|(_, held)| **held)
            .map(|(at, _)| (at, asked.about(at as usize)))
            .collect();
        // The deepest first, and each within the one before it: the nearest few are among the
        // nearest many, and moving them must not move a row out of those.
        let mut settled = found.len();
        for (at, depth) in depths.iter().rev().enumerate() {
            self.settle(&asked, &mut found[..settled], *depth);
            settled = settled.min(*depth);
            if at == 0 {
                found.truncate(settled);
            }
        }
        Some(found)
    }

    /// Put exactly the nearest `depth` of `found` first: those too close to the last of them to
    /// tell by their packed rows are told apart by the exact numbers.
    fn settle(&self, asked: &Asked<'_>, found: &mut [(u32, f32)], depth: usize) {
        if depth == 0 || depth >= found.len() {
            return;
        }
        let nearer = |a: &(u32, f32), b: &(u32, f32)| b.1.total_cmp(&a.1);
        let (_, last, _) = found.select_nth_unstable_by(depth - 1, nearer);
        // Both that one and another may be off by the doubt.
        let (last, apart) = (last.1, 2.0 * asked.doubt());
        let mut close: Vec<(f32, u32, f32)> = Vec::new();
        let (mut near, mut far) = (Vec::with_capacity(found.len()), Vec::new());
        for &(row, about) in found.iter() {
            if about > last + apart {
                near.push((row, about));
            } else if about >= last - apart {
                close.push((asked.exactly(row as usize), row, about));
            } else {
                far.push((row, about));
            }
        }
        let key = |row: u32| self.ids[row as usize];
        close.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| key(a.1).cmp(&key(b.1))));
        near.extend(close.into_iter().map(|(_, row, about)| (row, about)));
        near.append(&mut far);
        found.copy_from_slice(&near);
    }

    /// The stored f16 row of vector `i`.
    #[inline]
    #[must_use]
    pub fn row(&self, i: usize) -> &[f16] {
        &self.data[i * self.dims..(i + 1) * self.dims]
    }

    /// The f32 vector of row `i`.
    #[inline]
    #[must_use]
    pub fn get_f32(&self, i: usize) -> Vec<f32> {
        let row = self.row(i);
        let mut out = vec![0.0; row.len()];
        row.convert_to_f32_slice(&mut out);
        out
    }

    /// What [`cosine_sim`] says of `query` and row `i`, to the last bit, without unpacking the row.
    #[must_use]
    pub fn likeness(&self, query: &[f32], i: usize) -> f32 {
        // Unpacked many at a time: choosing the way this processor unpacks costs as much as doing it.
        const TOGETHER: usize = 256;
        let row = self.row(i);
        let whole = query.len().min(row.len()) / 16 * 16;
        let tail: f32 = query[whole..]
            .iter()
            .zip(&row[whole..])
            .map(|(x, y)| x * y.to_f32())
            .sum();
        let mut acc = [0.0f32; 16];
        let mut stored = [0.0f32; TOGETHER];
        for (asked, row) in query[..whole]
            .chunks(TOGETHER)
            .zip(row[..whole].chunks(TOGETHER))
        {
            let stored = &mut stored[..row.len()];
            row.convert_to_f32_slice(stored);
            for (x, y) in asked
                .as_chunks::<16>()
                .0
                .iter()
                .zip(stored.as_chunks::<16>().0)
            {
                for (slot, (p, q)) in acc.iter_mut().zip(x.iter().zip(y)) {
                    *slot += p * q;
                }
            }
        }
        acc.iter().sum::<f32>() + tail
    }

    /// Row index of a key.
    #[inline]
    #[must_use]
    pub fn index_of(&self, catalog_id: u32) -> Option<usize> {
        self.id_to_idx.get(&catalog_id).copied()
    }

    /// Top k by cosine over every row. Serves while the index builds, and ranks as the index path
    /// does when the caller applies the same rerank.
    #[must_use]
    pub fn brute_force_topk(&self, query: &[f32], k: usize) -> Vec<(u32, f32)> {
        let mut scores: Vec<(u32, f32)> = (0..self.n_vecs)
            .into_par_iter()
            .map(|i| (self.ids[i], cosine_sim_f16(query, self.row(i))))
            .collect();
        scores.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scores.truncate(k);
        scores
    }

    /// Mean of all vectors, used to centre similarity scores.
    #[must_use]
    pub fn compute_mean(&self) -> Vec<f32> {
        let n = self.n_vecs.max(1) as f32;
        let dims = self.dims;
        let mut sum = (0..self.n_vecs)
            .into_par_iter()
            .fold(
                || vec![0.0f32; dims],
                |mut acc, i| {
                    for (a, x) in acc.iter_mut().zip(self.row(i)) {
                        *a += x.to_f32();
                    }
                    acc
                },
            )
            .reduce(
                || vec![0.0f32; dims],
                |mut a, b| {
                    for (x, y) in a.iter_mut().zip(b) {
                        *x += y;
                    }
                    a
                },
            );
        sum.iter_mut().for_each(|x| *x /= n);
        sum
    }

    /// True when row `i` is the all zero placeholder of a failed embedding.
    #[must_use]
    pub fn is_zero_row(&self, i: usize) -> bool {
        self.row(i).iter().all(|x| x.to_bits() & 0x7fff == 0)
    }
}

/// Read `count` little endian f16 values in steps, so the file is never held twice.
fn read_f16s(path: &Path, count: usize) -> Result<Vec<f16>> {
    let mut file = std::fs::File::open(path)?;
    let mut out = Vec::with_capacity(count);
    let mut buffer = vec![0u8; 1 << 20];
    let mut held = 0usize;
    loop {
        let read = file.read(&mut buffer[held..])?;
        if read == 0 {
            break;
        }
        held += read;
        let whole = held - held % 2;
        out.extend(
            buffer[..whole]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| f16::from_le_bytes(*pair)),
        );
        buffer.copy_within(whole..held, 0);
        held -= whole;
    }
    Ok(out)
}

/// Little endian f32 values of a byte slice (length a multiple of 4).
#[must_use]
pub fn le_f32s(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

/// Little endian u32 values of a byte slice (length a multiple of 4).
#[must_use]
pub fn le_u32s(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

/// Cosine similarity of an f32 query and a stored f16 row. Vectors are unit length.
#[inline]
#[must_use]
pub fn cosine_sim_f16(query: &[f32], stored: &[f16]) -> f32 {
    query.iter().zip(stored).map(|(q, s)| q * s.to_f32()).sum()
}

/// Cosine similarity of two unit f32 slices.
#[inline]
#[must_use]
pub fn cosine_sim(a: &[f32], b: &[f32]) -> f32 {
    // Sixteen independent partial sums let the compiler use SIMD.
    let mut acc = [0.0f32; 16];
    let (ca, ra) = a.as_chunks::<16>();
    let (cb, rb) = b.as_chunks::<16>();
    let tail: f32 = ra.iter().zip(rb).map(|(x, y)| x * y).sum();
    for (x, y) in ca.iter().zip(cb) {
        for (slot, (p, q)) in acc.iter_mut().zip(x.iter().zip(y)) {
            *slot += p * q;
        }
    }
    acc.iter().sum::<f32>() + tail
}

/// Normalise a vector in place.
pub fn l2_normalize(v: &mut [f32]) {
    let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-8 {
        v.iter_mut().for_each(|x| *x /= norm);
    }
}

/// Unit sphere centroid of a set of normalised vectors, `dims` wide when the set is empty.
#[must_use]
pub fn sphere_mean(vecs: &[Vec<f32>], dims: usize) -> Vec<f32> {
    let mut sum = vec![0.0f32; dims];
    for v in vecs {
        for (s, x) in sum.iter_mut().zip(v.iter()) {
            *s += x;
        }
    }
    l2_normalize(&mut sum);
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s142_brute_force_ties_break_by_key_and_vectors_read_back() {
        let dir = std::env::temp_dir().join(format!("vectors_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (v, k) = (dir.join("v.bin"), dir.join("k.bin"));
        let row = |a: f32, b: f32| {
            [
                f16::from_f32(a).to_le_bytes(),
                f16::from_f32(b).to_le_bytes(),
            ]
            .concat()
        };
        std::fs::write(&v, [row(1.0, 0.0), row(0.0, 1.0), row(1.0, 0.0)].concat()).unwrap();
        std::fs::write(
            &k,
            [7u32, 8, 3]
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<u8>>(),
        )
        .unwrap();
        let store = VectorStore::load(&v, &k, 2).unwrap();
        assert_eq!(store.index_of(8), Some(1));
        let top = store.brute_force_topk(&[1.0, 0.0], 2);
        assert_eq!(top.iter().map(|t| t.0).collect::<Vec<_>>(), vec![3, 7]);
    }

    #[test]
    fn a_row_compared_as_it_is_stored_gives_the_same_number_as_one_unpacked() {
        let dims = 37;
        let value = |at: usize| f16::from_f32(((at * 7919 % 1000) as f32 / 500.0 - 1.0) / 6.0);
        let store =
            VectorStore::from_parts((0..dims * 3).map(value).collect(), vec![1, 2, 3], dims);
        let query: Vec<f32> = (0..dims).map(|at| (at as f32 * 0.37).sin() / 6.0).collect();
        for row in 0..3 {
            let unpacked = cosine_sim(&query, &store.get_f32(row));
            assert_eq!(store.likeness(&query, row).to_bits(), unpacked.to_bits());
        }
    }

    #[test]
    fn a_scan_of_packed_rows_finds_what_the_exact_numbers_find() {
        let (dims, rows) = (256, 3000);
        let mut state = 11_u32;
        let mut roll = || {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            f32::from((state >> 16) as i16) / 32_768.0
        };
        // Around a common middle, as the vectors of texts are.
        let middle: Vec<f32> = (0..dims).map(|_| roll()).collect();
        let mut vector = || {
            let mut out: Vec<f32> = middle.iter().map(|x| x + 0.8 * roll()).collect();
            l2_normalize(&mut out);
            out
        };
        let mut data: Vec<f16> = (0..rows)
            .flat_map(|_| vector())
            .map(f16::from_f32)
            .collect();
        data[5 * dims..6 * dims].fill(f16::ZERO);
        let store = VectorStore::from_parts(data, (100..).take(rows).collect(), dims);
        for _ in 0..20 {
            let query = vector();
            let mut exact: Vec<(f32, u32)> = (0..rows)
                .filter(|row| !store.is_zero_row(*row))
                .map(|row| (store.likeness(&query, row), row as u32))
                .collect();
            exact.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            let depths = [1, 40, 800, 2500];
            let found = store.scan(&query, &depths).unwrap();
            assert_eq!(found.len(), 2500);
            for depth in depths {
                let set = |rows: &mut dyn Iterator<Item = u32>| -> std::collections::BTreeSet<u32> {
                    rows.collect()
                };
                let (ours, theirs) = (
                    set(&mut found[..depth].iter().map(|one| one.0)),
                    set(&mut exact[..depth].iter().map(|one| one.1)),
                );
                assert_eq!(ours, theirs, "the first {depth}");
            }
        }
        let query = vector();
        let asked = store.asked(&query);
        assert!(asked.doubt() > 0.0 && asked.doubt() < 0.0005);
        for (row, about) in store.scan(&query, &[rows * 2]).unwrap() {
            let apart = (about - asked.exactly(row as usize)).abs();
            assert!(apart <= asked.doubt() / 2.0, "row {row} is {apart} off");
        }
        assert_eq!(store.scan(&vector(), &[rows * 2]).unwrap().len(), rows - 1);
        assert!(store.scan(&[1.0], &[5]).is_none());
        assert!(store.scan_is_quicker(800) && !store.scan_is_quicker(8));
    }

    #[test]
    fn a_short_vector_file_is_refused() {
        let dir = std::env::temp_dir().join(format!("vectors_short_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (v, k) = (dir.join("v.bin"), dir.join("k.bin"));
        std::fs::write(&v, [0u8; 3]).unwrap();
        std::fs::write(&k, [1u8, 0, 0, 0]).unwrap();
        assert!(VectorStore::load(&v, &k, 2).is_err());
    }
}
