//! Title facts, vectors and the index, read through one data manifest. Nothing here decides who
//! may see a title.

pub mod attributes;
pub mod catalog;
pub mod centroid;
pub mod channels;
pub mod cluster;
pub mod coverage;
pub mod dataset;
pub mod det;
pub mod events;
pub mod fresh;
pub mod groups;
pub mod index;
pub mod kept;
pub mod manifest;
pub mod names;
pub mod near;
pub mod people;
pub mod profiles;
pub mod quality;
mod row_prefixes;
#[cfg(feature = "sample")]
pub mod sample;
pub mod seasons;
pub mod sqlite;
pub mod support;
pub mod taxonomy;
pub mod texts;
pub mod topics;
pub mod vectors;
pub mod vibe;

pub use catalog::{CatalogMap, SharedCatalog, item_key};
pub use dataset::{DataSet, DataSlot, SwapError};
pub use index::{HnswIndex, IndexStamp};
pub use manifest::{DataFiles, DataTrust, DatasetManifest, FileEntry, ManifestError, role};
pub use row_prefixes::TAXONOMY_PREFIX_DEPTH;
pub use vectors::VectorStore;
