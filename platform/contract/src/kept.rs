//! What a core keeps on its own device across a restart (decision 82, D1b).
//!
//! These are not messages between parts: the only reader is the core, or its offline layer, on
//! the next start. They live here so one schema carries them on both wires. A JSON handle keeps
//! them as the JSON it always wrote, byte for byte; a protobuf handle keeps them as
//! `contract.v1.Kept*`. None of them is a root of the generated client types, so no host sees them.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::command::CommandOp;
use crate::core_msg::DownloadView;

wire! {
    /// What survives a restart of a session. Only the refresh token: the access token is short
    /// lived.
    pub struct KeptSession {
        pub refresh_token: String,
        pub user_id: String,
        pub email: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub profile: Option<String>,
        /// True when the kept profile's home is the Kids home.
        #[serde(default, skip_serializing_if = "core::ops::Not::not")]
        pub kids: bool,
        /// Wall time of the last activity, so time away reaches across a restart.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub seen_ms: Option<u64>,
    }

    /// One kept answer of the offline layer. Its body is in the store under `store_key`.
    pub struct KeptEntry {
        pub store_key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub scope: Option<String>,
        pub ttl_ms: u64,
        pub stored_mono: u64,
        pub boot: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub etag: Option<String>,
        pub bytes: u64,
        pub seq: u64,
        /// True after the server said this changed.
        #[serde(default)]
        pub stale: bool,
    }

    /// The part of the offline layer's cache that survives a restart.
    #[derive(Default)]
    pub struct KeptIndex {
        #[serde(default)]
        pub entries: BTreeMap<String, KeptEntry>,
        #[serde(default)]
        pub cursors: BTreeMap<String, String>,
        #[serde(default)]
        pub next: u64,
    }

    /// One download, of any profile that signed in here.
    pub struct KeptDownload {
        pub scope: String,
        pub item: DownloadView,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub sha256: Option<String>,
    }

    /// Every download on this device.
    #[derive(Default)]
    pub struct KeptDownloads {
        #[serde(default)]
        pub items: Vec<KeptDownload>,
        /// True once the viewer let downloads use any network.
        #[serde(default)]
        pub any_network: bool,
    }

    /// One command the offline layer holds until the server acknowledges it.
    pub struct KeptCommand {
        pub seq: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub scope: Option<String>,
        pub op: CommandOp,
        pub mono_ms: u64,
        pub boot: String,
        /// Bytes this takes in the store. Counted on load, never kept.
        #[serde(skip)]
        pub bytes: u64,
        /// Kept for this session only: never written, so never deleted and gone on the next
        /// start. Skipped, and false by default, so an op read back from the store is a stored
        /// one.
        #[serde(skip)]
        pub session_only: bool,
    }
}
