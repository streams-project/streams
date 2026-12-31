//! The catalogue: one read only SQLite file loaded into a map behind an atomic pointer. It is read
//! once at load and at reload, never on the request path.

use crate::det::HashMap;
use anyhow::Result;
use arc_swap::ArcSwap;
use rusqlite::Connection;
use server_domain::catalog::{CatalogItem, compute_flags};
use server_domain::words::{Said, Word, Words};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tracing::{info, warn};

mod certs;
mod index;
mod items;
mod keys;
mod load;
mod overlays;

pub use certs::*;
pub use index::*;
pub use items::Items;
pub use keys::*;
pub use load::{load_catalog, make_shared_catalog};
pub use overlays::*;

#[cfg(test)]
mod tests;
