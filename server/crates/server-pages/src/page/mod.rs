mod access;
mod charts;
mod clusters;
mod compose;
mod context;
mod entry;
mod events;
mod genre;
mod kids_collections;
mod moods;
mod names;
mod requests;
mod retrieval;
mod stats;
mod topics;
mod tuning;
mod types;

pub use access::*;
pub(crate) use clusters::SharedClusterPool;
pub use context::*;
pub(crate) use names::*;
pub(crate) use requests::SharedRequestPool;
pub use requests::{FIRST_SCREEN, MAX_ROW_DEPTH};
pub use stats::entry_noise;
pub(crate) use stats::*;
pub use tuning::*;
pub use types::*;

/// Pre-baked non-personal catalog rows & pools shared across all users for one `(dataset, surface, genre, tier, slot)`.
#[derive(Clone)]
pub struct SharedPagePool {
    pub(crate) collection_rows: Option<Vec<Row>>,
    pub(crate) requests: Option<SharedRequestPool>,
    pub(crate) clusters: Option<SharedClusterPool>,
    pub(crate) charts: Vec<Row>,
    pub(crate) new_row_pool: Option<Row>,
    pub(crate) popular_row_pool: Option<Row>,
    pub(crate) hero_pool: Option<std::sync::Arc<crate::hero::HeroPool>>,
    pub(crate) en_tiles_tier: &'static str,
    pub(crate) en_tiles:
        rustc_hash::FxHashMap<u32, (server_rules::TierVisible, server_rules::answer::SafeTile)>,
}

impl SharedPagePool {
    #[must_use]
    pub fn approx_bytes(&self) -> usize {
        let mut bytes = 512usize;
        if let Some(req) = &self.requests {
            bytes += req.approx_bytes();
        }
        if let Some(cl) = &self.clusters {
            bytes += cl.approx_bytes();
        }
        for r in self
            .charts
            .iter()
            .chain(self.new_row_pool.iter())
            .chain(self.popular_row_pool.iter())
            .chain(self.collection_rows.iter().flatten())
        {
            bytes += r.items.len() * 64 + 128;
        }
        bytes += self.en_tiles.len() * 512;
        bytes
    }

    pub(crate) fn collect_item_ids(&self) -> Vec<u32> {
        let mut seen = HashSet::default();
        let mut out = Vec::new();
        let mut push_id = |id: u32| {
            if seen.insert(id) {
                out.push(id);
            }
        };
        if let Some(reqs) = &self.requests {
            for r in &reqs.requests {
                for item in &r.row.items {
                    push_id(item.id);
                }
            }
        }
        if let Some(cl) = &self.clusters {
            for seed in cl.seeds.iter().flatten() {
                for item in &seed.items {
                    push_id(item.id);
                }
            }
        }
        for r in self
            .charts
            .iter()
            .chain(self.new_row_pool.iter())
            .chain(self.popular_row_pool.iter())
            .chain(self.collection_rows.iter().flatten())
        {
            for item in &r.items {
                push_id(item.id);
            }
        }
        out
    }
}

use crate::mmr::{filter_outliers, greedy_mmr, mean_pairwise_cosine};
use crate::titles::{byw_title, clamp_words, derive_title};
use rayon::prelude::*;
use serde::Serialize;
use server_catalog::DataSet;
use server_catalog::catalog::CatalogMap;
use server_catalog::centroid::CentroidVault;
use server_catalog::cluster::ClusterSeeds;
use server_catalog::det::{HashMap, HashSet};
use server_catalog::taxonomy::TaxonomyStore;
use server_catalog::vectors::{VectorStore, cosine_sim, l2_normalize};
use server_domain::catalog::CatalogItem;
pub use server_rules::{Tier, audience_fits, eligible, is_childrens_title, kid_interest};
use std::collections::VecDeque;
