//! The private route between server and finder. The finder returns facts and no order.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::driver::KeySystem;
use crate::hello::ServiceState;
use crate::play::AttemptKind;
use crate::title::{EpisodeRef, TitleKey};

words! {
    /// How a search for sources ended.
    pub enum FindOutcome {
        Found,
        Partial,
        NotFound,
        Pending,
    }
}

words! {
    /// Whether a resolved source link may be reused across viewers on the server.
    /// Absent defaults to `Private` (fail-closed: never shared across users).
    pub enum CacheScope {
        /// Tied to one user or session; never shared across viewers.
        Private,
        /// Public / long-lived link safe to reuse across viewers until `ttl_s` expires.
        Shared,
    }
}

wire! {
    /// Title facts come from the server, so a finder never looks them up.
    pub struct FindRequest {
        pub title: TitleKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
        pub name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub year: Option<u32>,
        /// Total time this search may take.
        pub budget_ms: u32,
        /// External IMDb identifier when known (e.g. `tt0063350`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub imdb_id: Option<String>,
        /// ISO 639-1 original language of the title when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub original_language: Option<String>,
        /// True when the catalogue marks this title as anime.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub is_anime: Option<bool>,
        /// Alternate and original-language names of the title.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub other_names: Vec<String>,
        /// Runtime in minutes (movie runtime or median episode runtime) when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub runtime_min: Option<u32>,
    }

    /// One source as facts. The server turns these into ranked attempts.
    pub struct FoundSource {
        pub url: String,
        pub kind: AttemptKind,
        pub group: String,
        pub headers: BTreeMap<String, String>,
        pub verified: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub container: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub height: Option<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub audio: Vec<String>,
        /// Key system a protected source requires. The server holds every licence address.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub key_system: Option<KeySystem>,
        /// How many seconds this link remains valid (e.g. 86400 for 24h+ links).
        /// Absent means do not cache past the play session.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub ttl_s: Option<u32>,
        /// Whether a cached link may be reused across viewers. Absent defaults to `Private`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub cache_scope: Option<CacheScope>,
    }

    /// Answer, possibly partial when the budget ran out.
    pub struct FindAnswer {
        pub outcome: FindOutcome,
        pub sources: Vec<FoundSource>,
        /// Read the rest through `/v1/find/{job}`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub job: Option<String>,
    }

    /// Health of one source slot inside a finder.
    pub struct SlotHealth {
        pub name: String,
        pub state: ServiceState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub consecutive_failures: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub resting_remaining_s: Option<u32>,
    }

    /// `/v1/health` of a finder.
    pub struct FinderHealth {
        pub build: String,
        pub state: ServiceState,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub slots: Vec<SlotHealth>,
    }
}
