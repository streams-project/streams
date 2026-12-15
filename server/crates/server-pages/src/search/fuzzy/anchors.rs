//! Bit-sliced Bloom signatures for a lossless substring filter.

use super::{BitsQuery, Name, title};

const COLUMNS: usize = 128;
const WORD_BITS: usize = u64::BITS as usize;
const WIDTH: usize = 3;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const DENSE_DIVISOR: usize = 8;

#[derive(Debug)]
pub(super) struct Anchors {
    // Words for each hash bit are contiguous so a query only reads its selected columns.
    words: Box<[u64]>,
    blocks: usize,
}

impl Anchors {
    pub(super) fn build(primary: &[(usize, f32)], rows: &[Name]) -> Option<Self> {
        let blocks = primary.len().div_ceil(WORD_BITS);
        if blocks > MAX_BYTES / (size_of::<u64>() * COLUMNS) {
            return None;
        }
        let mut words = vec![0u64; blocks * COLUMNS];
        for (position, &(row, _)) in primary.iter().enumerate() {
            let block = position / WORD_BITS;
            let bit = 1 << (position % WORD_BITS);
            let mut chars = title(&rows[row]).chars();
            let (Some(a), Some(b)) = (chars.next(), chars.next()) else {
                continue;
            };
            let mut pair = [a, b];
            for c in chars {
                for column in columns([pair[0], pair[1], c]) {
                    words[column * blocks + block] |= bit;
                }
                pair = [pair[1], c];
            }
        }
        Some(Self {
            words: words.into_boxed_slice(),
            blocks,
        })
    }

    /// Return false without visiting when the query has too few separated grams or when
    /// column populations predict a dense union. The caller can then use the sorted trie.
    pub(super) fn candidates(
        &self,
        query: &BitsQuery<'_>,
        title_count: usize,
        mut visit: impl FnMut(usize),
    ) -> bool {
        let chars = query.chars;
        let edits = query.edits;
        if chars.len() < (edits + 1) * (WIDTH + 1) - 1 {
            return false;
        }

        // Each of k edits can touch at most one of k+1 trigrams separated by a scalar.
        // Choose the set with the smallest sum of sampled per-gram populations.
        // Sampling influences work selection only; actual retrieval uses every block.
        let step = self.blocks.div_ceil(16).max(1);
        let sampled = self.blocks.div_ceil(step) * WORD_BITS;
        let mut grams = [[0; 3]; 3];
        let mut costs = [[usize::MAX; 64]; 3];
        let mut last = [[0; 64]; 3];
        let end = chars.len() - WIDTH;
        for (offset, chars) in chars.windows(WIDTH).enumerate() {
            let bits = columns([chars[0], chars[1], chars[2]]);
            let bound = (0..self.blocks)
                .step_by(step)
                .map(|block| self.intersect(bits, block).count_ones() as usize)
                .sum::<usize>();
            for prior in 0..=edits {
                let combined = if prior == 0 {
                    bound
                } else if offset > WIDTH {
                    costs[prior - 1][offset - WIDTH - 1].saturating_add(bound)
                } else {
                    usize::MAX
                };
                if offset == 0 || combined < costs[prior][offset - 1] {
                    costs[prior][offset] = combined;
                    last[prior][offset] = offset;
                } else {
                    costs[prior][offset] = costs[prior][offset - 1];
                    last[prior][offset] = last[prior][offset - 1];
                }
            }
        }
        if costs[edits][end] > sampled / DENSE_DIVISOR {
            return false;
        }
        let mut bound = end;
        for prior in (0..=edits).rev() {
            let offset = last[prior][bound];
            grams[prior] = columns([chars[offset], chars[offset + 1], chars[offset + 2]]);
            bound = offset.saturating_sub(WIDTH + 1);
        }

        let mut masks = Vec::with_capacity(self.blocks);
        let mut total = 0;
        for block in 0..self.blocks {
            let candidates = grams[..=edits]
                .iter()
                .fold(0, |bits, &gram| bits | self.intersect(gram, block));
            total += candidates.count_ones() as usize;
            if total > title_count / DENSE_DIVISOR {
                return false;
            }
            masks.push(candidates);
        }
        for (block, mut candidates) in masks.into_iter().enumerate() {
            while candidates != 0 {
                visit(block * WORD_BITS + candidates.trailing_zeros() as usize);
                candidates &= candidates - 1;
            }
        }
        true
    }

    fn intersect(&self, bits: [usize; 3], block: usize) -> u64 {
        let [a, b, c] = bits.map(|bit| self.words[bit * self.blocks + block]);
        a & b & c
    }

    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.words.len() * size_of::<u64>() + size_of::<Self>()
    }
}

fn columns([a, b, c]: [char; WIDTH]) -> [usize; 3] {
    // Each scalar takes up to 21 bits. The avalanche keeps nearby Unicode values from
    // clustering. Collisions can only add candidates.
    let key = (u64::from(a) << 42) | (u64::from(b) << 21) | u64::from(c);
    let mix = (key ^ (key >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let mix = (mix ^ (mix >> 27)).wrapping_mul(0x94d049bb133111eb);
    let mix = mix ^ (mix >> 31);
    [
        (mix & 31) as usize,
        32 + ((mix >> 5) & 31) as usize,
        64 + ((mix >> 10) & 63) as usize,
    ]
}
