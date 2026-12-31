//! Compiled title candidates for the fixed taxonomy queries at their common depth.
//! A generation-bound file lets a restarted server reuse compilation work.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use sha2::{Digest, Sha256};

use crate::index::{HnswIndex, IndexStamp};
use crate::taxonomy::TaxonomyStore;
use crate::{DataSet, dataset::rank_neighbours};

/// The common ANN depth used by fixed taxonomy rows and the Kids collections.
pub const TAXONOMY_PREFIX_DEPTH: usize = 500;
// Keep the decoded table under about 8 MiB of IDs per dataset generation.
const MAX_ROWS: usize = 4096;
const MAX_BYTES: u64 = (72 + MAX_ROWS * (2 + TAXONOMY_PREFIX_DEPTH * 4)) as u64;
// Change this marker whenever query semantics or serialized representation changes.
const MAGIC: &[u8; 8] = b"ROWANN02";
type Rows = Vec<Arc<[u32]>>;

pub(crate) struct RowPrefixes {
    index: Weak<HnswIndex>,
    adult: Arc<TaxonomyStore>,
    kids: Arc<TaxonomyStore>,
    adult_rows: Rows,
    kids_rows: Rows,
}

impl RowPrefixes {
    pub(crate) fn get(
        &self,
        index: &HnswIndex,
        taxonomy: &TaxonomyStore,
        row: usize,
    ) -> Option<Arc<[u32]>> {
        if !std::ptr::eq(self.index.as_ptr(), index) {
            return None;
        }
        let rows = if std::ptr::eq(self.adult.as_ref(), taxonomy) {
            &self.adult_rows
        } else if std::ptr::eq(self.kids.as_ref(), taxonomy) {
            &self.kids_rows
        } else {
            return None;
        };
        rows.get(row).cloned()
    }
}

fn identity(data: &DataSet, stamp: &IndexStamp) -> [u8; 32] {
    let mut hash = Sha256::new();
    for field in [&stamp.data_hash, &stamp.options, &stamp.index_sha256] {
        hash.update((field.len() as u64).to_le_bytes());
        hash.update(field.as_bytes());
    }
    hash.update((TAXONOMY_PREFIX_DEPTH as u64).to_le_bytes());
    for taxonomy in [&data.taxonomy, &data.kids_taxonomy] {
        hash.update((taxonomy.entries.len() as u64).to_le_bytes());
        for row in &taxonomy.entries {
            hash.update((row.embedding.len() as u64).to_le_bytes());
            for value in &row.embedding {
                hash.update(value.to_bits().to_le_bytes());
            }
        }
    }
    hash.finalize().into()
}

fn sidecar(index: &Path) -> PathBuf {
    let mut name = index.as_os_str().to_owned();
    name.push(".rows");
    name.into()
}

fn take<'a>(input: &mut &'a [u8], len: usize) -> Option<&'a [u8]> {
    let (prefix, rest) = input.split_at_checked(len)?;
    *input = rest;
    Some(prefix)
}

fn known_unique(ids: &[u32], data: &DataSet) -> bool {
    let mut seen = crate::det::HashSet::default();
    ids.iter()
        .all(|id| data.vectors.index_of(*id).is_some() && seen.insert(*id))
}

fn decode(
    data: &DataSet,
    index: &HnswIndex,
    bytes: &[u8],
    identity: &[u8; 32],
) -> Option<(Rows, Rows)> {
    let mut input = bytes;
    if take(&mut input, 8)? != MAGIC || take(&mut input, 32)? != identity {
        return None;
    }
    let checksum = take(&mut input, 32)?;
    if &Sha256::digest(input)[..] != checksum {
        return None;
    }
    let mut read = |count: usize| -> Option<Rows> {
        (0..count)
            .map(|_| {
                let len = usize::from(u16::from_le_bytes(take(&mut input, 2)?.try_into().ok()?));
                if len > TAXONOMY_PREFIX_DEPTH.min(index.len()) {
                    return None;
                }
                let block = take(&mut input, len * 4)?;
                let ids: Vec<u32> = block
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .copied()
                    .map(u32::from_le_bytes)
                    .collect();
                if !known_unique(&ids, data) {
                    return None;
                }
                Some(ids.into())
            })
            .collect()
    };
    let adult = read(data.taxonomy.entries.len())?;
    let kids = read(data.kids_taxonomy.entries.len())?;
    input.is_empty().then_some((adult, kids))
}

fn encode(identity: &[u8; 32], rows: impl IntoIterator<Item = Arc<[u32]>>) -> Vec<u8> {
    let mut result = Vec::new();
    result.extend_from_slice(MAGIC);
    result.extend_from_slice(identity);
    result.extend_from_slice(&[0; 32]);
    for row in rows {
        result.extend_from_slice(&(row.len() as u16).to_le_bytes());
        for key in row.iter() {
            result.extend_from_slice(&key.to_le_bytes());
        }
    }
    let hash = Sha256::digest(&result[72..]);
    result[40..72].copy_from_slice(&hash);
    result
}

fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let mut temp: OsString = path.as_os_str().to_owned();
    temp.push(format!(
        ".tmp.{}.{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let temp = PathBuf::from(temp);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let written = file.write_all(bytes);
    drop(file);
    let result = written.and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn compile(data: &DataSet, taxonomy: &TaxonomyStore, index: &HnswIndex) -> anyhow::Result<Rows> {
    // The caller is already a background worker. Leave the request worker pool alone.
    taxonomy
        .entries
        .iter()
        .map(|entry| {
            // The way a live search would go, so a kept row holds what a live one would.
            let mut hits = match data.keys_scanned(&entry.embedding, TAXONOMY_PREFIX_DEPTH) {
                Some(hits) => hits,
                None => index.search(&entry.embedding, TAXONOMY_PREFIX_DEPTH)?,
            };
            rank_neighbours(&data.catalog, &mut hits);
            let ids: Vec<_> = hits.into_iter().map(|(key, _)| key).collect();
            anyhow::ensure!(
                ids.len() <= TAXONOMY_PREFIX_DEPTH.min(index.len()) && known_unique(&ids, data),
                "taxonomy query returned invalid or duplicate IDs"
            );
            Ok(ids.into())
        })
        .collect()
}

pub(crate) fn prepare(
    data: &DataSet,
    index: Arc<HnswIndex>,
    index_path: &Path,
    stamp: &IndexStamp,
) -> anyhow::Result<Option<RowPrefixes>> {
    let count = data
        .taxonomy
        .entries
        .len()
        .saturating_add(data.kids_taxonomy.entries.len());
    if !(1..=MAX_ROWS).contains(&count) {
        return Ok(None);
    }
    let identity = identity(data, stamp);
    let path = sidecar(index_path);
    let found = std::fs::File::open(&path).ok().and_then(|file| {
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 <= MAX_BYTES)
            .then(|| decode(data, &index, &bytes, &identity))
            .flatten()
    });
    let (adult_rows, kids_rows) = if let Some(rows) = found {
        tracing::info!(count, "Loaded compiled taxonomy rows");
        rows
    } else {
        let adult = compile(data, &data.taxonomy, &index)?;
        let kids = compile(data, &data.kids_taxonomy, &index)?;
        let bytes = encode(&identity, adult.iter().chain(&kids).cloned());
        if let Err(error) = save(&path, &bytes) {
            tracing::warn!("Compiled taxonomy rows are available in memory: {error}");
        }
        tracing::info!(count, "Compiled taxonomy rows");
        (adult, kids)
    };
    Ok(Some(RowPrefixes {
        index: Arc::downgrade(&index),
        adult: data.taxonomy.clone(),
        kids: data.kids_taxonomy.clone(),
        adult_rows,
        kids_rows,
    }))
}
