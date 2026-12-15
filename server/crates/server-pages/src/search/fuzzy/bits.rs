//! Bit-parallel optimal string alignment for queries of at most 63 Unicode scalars.

use server_catalog::det::HashMap;

use super::MAX_EDITS;

pub(super) struct BitsQuery<'a> {
    pub(super) chars: &'a [char],
    pub(super) edits: usize,
    masks: HashMap<char, u64>,
    terminal: u64,
    valid: u64,
}

impl<'a> BitsQuery<'a> {
    pub(super) fn new(chars: &'a [char], edits: usize) -> Option<Self> {
        if chars.len() >= u64::BITS as usize {
            return None;
        }
        let mut masks = HashMap::default();
        for (i, &letter) in chars.iter().enumerate() {
            *masks.entry(letter).or_default() |= 1 << (i + 1);
        }
        let terminal = 1 << chars.len();
        let valid = terminal | (terminal - 1);
        Some(Self {
            chars,
            edits,
            masks,
            terminal,
            valid,
        })
    }

    pub(super) fn matches(&self, name: &str) -> bool {
        // At each budget, bit j marks a reachable query prefix of j scalars.
        let mut previous = std::array::from_fn(|budget| ((1 << (budget + 1)) - 1) & self.valid);
        let mut before = [0; MAX_EDITS + 1];
        let mut previous_mask = 0;
        for letter in name.chars() {
            let mask = self.masks.get(&letter).copied().unwrap_or(0);
            let mut current = [0; MAX_EDITS + 1];
            current[0] = (previous[0] << 1) & mask;
            for budget in 1..=self.edits {
                let lower = previous[budget - 1];
                let unchanged = (previous[budget] << 1) & mask;
                let swapped = (before[budget - 1] << 2) & (mask << 1) & previous_mask;
                let insertion = current[budget - 1] << 1;
                let substitution = lower << 1;
                current[budget] =
                    (unchanged | swapped | lower | insertion | substitution) & self.valid;
            }
            if current[self.edits] == 0 {
                return false;
            }
            before = previous;
            previous = current;
            previous_mask = mask;
        }
        previous[self.edits] & self.terminal != 0
    }
}
