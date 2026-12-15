//! Permissible offline media download state machine (`no_std` + `alloc`).
//!
//! Enforces explicit media download rights (`RightsPolicy`), chunked media and sidecar subtitle
//! (`.vtt` / `.srt`) progress tracking, pause/resume/cancel/complete transitions, expiry sweeping,
//! and strict storage byte-budget accounting with optional LRU eviction of completed items.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use contract::{EpisodeRef, TitleKey};
use serde::{Deserialize, Serialize};

mod range;
mod snapshot;
pub use range::{AcceptedMediaRange, MediaRange, MediaRangeError, MediaRangeResponse, StrongEtag};
pub use snapshot::{DownloadSnapshotError, MAX_DOWNLOAD_SNAPSHOT_BYTES};

/// Permissible media rights attached to a downloadable asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RightsPolicy {
    pub downloadable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_ms: Option<u64>,
}

impl RightsPolicy {
    /// True when the asset may be downloaded and has not expired at `now_ms`.
    #[must_use]
    pub const fn is_permitted(&self, now_ms: u64) -> bool {
        if !self.downloadable {
            return false;
        }
        match self.expires_at_ms {
            Some(exp) => now_ms < exp,
            None => true,
        }
    }
}

/// Supported offline sidecar subtitle formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleFormat {
    Vtt,
    Srt,
}

impl SubtitleFormat {
    /// Canonical lowercase extension (`"vtt"` or `"srt"`).
    #[must_use]
    pub const fn ext(self) -> &'static str {
        match self {
            Self::Vtt => "vtt",
            Self::Srt => "srt",
        }
    }

    /// Infer subtitle format from a filename, path, or URL extension.
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let bare = path.split(['?', '#']).next().unwrap_or(path);
        let lower = bare.to_ascii_lowercase();
        if lower.ends_with(".vtt") {
            Some(Self::Vtt)
        } else if lower.ends_with(".srt") {
            Some(Self::Srt)
        } else {
            None
        }
    }
}

/// Sidecar subtitle track queued alongside an offline media download.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadSubtitleTrack {
    pub lang: String,
    pub format: SubtitleFormat,
    pub url: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
}

impl DownloadSubtitleTrack {
    /// True when all subtitle bytes have been downloaded.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.downloaded_bytes >= self.total_bytes
    }
}

/// Lifecycle state of one [`DownloadJob`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    Queued,
    Downloading,
    Paused,
    Completed,
    Cancelled,
    Expired,
}

impl DownloadState {
    /// True when no further state transitions or byte progress can occur.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Expired)
    }

    /// True while this job counts against the store's storage byte budget.
    #[must_use]
    pub const fn holds_storage(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Downloading | Self::Paused | Self::Completed
        )
    }
}

/// Reasons a download operation was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadError {
    NotPermitted,
    Expired,
    InvalidTotalBytes,
    DuplicateJob,
    BudgetExceeded {
        needed: u64,
        available: u64,
    },
    NotFound,
    InvalidTransition {
        from: DownloadState,
        action: &'static str,
    },
    ChunkOverflow,
    InvalidSubtitleIndex,
    IncompleteTransfer,
    IntegrityFailure,
    InvalidChunkKey,
    InvalidGrant,
}

/// Input parameters to enqueue a new offline media download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadRequest {
    pub id: String,
    pub title: TitleKey,
    pub episode: Option<EpisodeRef>,
    pub media_url: String,
    pub total_bytes: u64,
    pub rights: RightsPolicy,
    pub subtitles: Vec<DownloadSubtitleTrack>,
}

/// Tracked state for one offline media + sidecar subtitle download.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadJob {
    pub id: String,
    pub title: TitleKey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<EpisodeRef>,
    pub media_url: String,
    /// Server-authorized whole-file SHA-256 digest, when admitted from a grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expected_sha256: Option<String>,
    /// Set only after the streamed file digest matches `expected_sha256`.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    sha256_verified: bool,
    /// Profile that authenticated the grant, checked against snapshot ownership.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grant_profile_id: Option<String>,
    pub state: DownloadState,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    /// Strong entity version of a direct-file HTTP transfer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    media_validator: Option<StrongEtag>,
    /// Distinguishes pinned checkpoints from legacy byte counts even if a tag is missing.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    range_checkpoint: bool,
    /// Binds in-flight work to this job instance. Restores get a fresh identity.
    #[serde(skip)]
    range_owner: Arc<()>,
    /// Next authenticated chunk. Legacy progress is never treated as verified.
    #[serde(default)]
    pub next_chunk_index: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtitles: Vec<DownloadSubtitleTrack>,
    pub rights: RightsPolicy,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub last_accessed_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at_ms: Option<u64>,
}

impl DownloadJob {
    /// Expected SHA-256 digest for grant-backed media, if present.
    #[must_use]
    pub fn expected_sha256(&self) -> Option<&str> {
        self.expected_sha256.as_deref()
    }

    /// Total reserved storage bytes (media + sidecar subtitles) if active or completed, else `0`.
    #[must_use]
    pub fn reserved_bytes(&self) -> u64 {
        if !self.state.holds_storage() {
            return 0;
        }
        checked_total_bytes(self.total_bytes, &self.subtitles).unwrap_or(u64::MAX)
    }

    /// Total bytes downloaded so far across media and sidecar subtitles.
    #[must_use]
    pub fn downloaded_total_bytes(&self) -> u64 {
        self.subtitles
            .iter()
            .fold(self.downloaded_bytes, |total, track| {
                total.saturating_add(track.downloaded_bytes)
            })
    }

    /// Whole percentage (`0..=100`) of media + subtitles downloaded.
    #[must_use]
    pub fn progress_percent(&self) -> u8 {
        let denom = checked_total_bytes(self.total_bytes, &self.subtitles).unwrap_or(u64::MAX);
        if denom == 0 {
            return 0;
        }
        let pct = u128::from(self.downloaded_total_bytes()) * 100 / u128::from(denom);
        u8::try_from(pct.min(100)).unwrap_or(100)
    }

    /// True when the rights policy has expired at `now_ms`.
    #[must_use]
    pub const fn is_expired(&self, now_ms: u64) -> bool {
        match self.rights.expires_at_ms {
            Some(exp) => now_ms >= exp,
            None => false,
        }
    }

    /// True when the main media file and all sidecar subtitle tracks have reached 100%.
    #[must_use]
    pub fn all_bytes_transferred(&self) -> bool {
        self.downloaded_bytes == self.total_bytes
            && self
                .subtitles
                .iter()
                .all(DownloadSubtitleTrack::is_complete)
    }
}

fn checked_total_bytes(media: u64, subtitles: &[DownloadSubtitleTrack]) -> Option<u64> {
    subtitles
        .iter()
        .try_fold(media, |total, track| total.checked_add(track.total_bytes))
}

fn valid_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Deterministic in-memory offline download store enforcing rights and storage budgets.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DownloadStore {
    max_bytes: u64,
    evict_completed_on_pressure: bool,
    jobs: BTreeMap<String, DownloadJob>,
}

impl DownloadStore {
    /// Create a store bounded by `max_bytes` (strict refusal when full by default).
    #[must_use]
    pub const fn new(max_bytes: u64) -> Self {
        Self {
            max_bytes,
            evict_completed_on_pressure: false,
            jobs: BTreeMap::new(),
        }
    }

    /// Enable or disable LRU eviction of oldest `Completed` jobs when budget pressure occurs.
    #[must_use]
    pub const fn with_lru_eviction(mut self, allow: bool) -> Self {
        self.evict_completed_on_pressure = allow;
        self
    }

    /// Configured storage budget cap in bytes.
    #[must_use]
    pub const fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    /// Storage bytes currently held by queued, active, paused, and completed jobs.
    #[must_use]
    pub fn used_bytes(&self) -> u64 {
        self.jobs
            .values()
            .fold(0u64, |acc, j| acc.saturating_add(j.reserved_bytes()))
    }

    /// Remaining storage bytes available under `max_bytes`.
    #[must_use]
    pub fn available_bytes(&self) -> u64 {
        self.max_bytes.saturating_sub(self.used_bytes())
    }

    /// Read a job by identifier.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&DownloadJob> {
        self.jobs.get(id)
    }

    /// Iterate over all tracked jobs in deterministic ID order.
    pub fn jobs(&self) -> impl Iterator<Item = &DownloadJob> {
        self.jobs.values()
    }

    /// Enqueue a permissible media download after validating rights and storage budget.
    pub fn enqueue(
        &mut self,
        req: DownloadRequest,
        now_ms: u64,
    ) -> Result<&DownloadJob, DownloadError> {
        if !req.rights.downloadable {
            return Err(DownloadError::NotPermitted);
        }
        if req.rights.expires_at_ms.is_some_and(|exp| now_ms >= exp) {
            return Err(DownloadError::Expired);
        }
        if req.total_bytes == 0 || req.id.trim().is_empty() {
            return Err(DownloadError::InvalidTotalBytes);
        }
        if let Some(existing) = self.jobs.get(&req.id)
            && !matches!(
                existing.state,
                DownloadState::Cancelled | DownloadState::Expired
            )
        {
            return Err(DownloadError::DuplicateJob);
        }

        let needed = checked_total_bytes(req.total_bytes, &req.subtitles)
            .ok_or(DownloadError::InvalidTotalBytes)?;

        if needed > self.max_bytes {
            return Err(DownloadError::BudgetExceeded {
                needed,
                available: self.available_bytes(),
            });
        }

        if needed > self.available_bytes() {
            if self.evict_completed_on_pressure {
                self.evict_completed_for(needed);
            }
            let available = self.available_bytes();
            if needed > available {
                return Err(DownloadError::BudgetExceeded { needed, available });
            }
        }

        let job = DownloadJob {
            id: req.id.clone(),
            title: req.title,
            episode: req.episode,
            media_url: req.media_url,
            expected_sha256: None,
            sha256_verified: false,
            grant_profile_id: None,
            state: DownloadState::Queued,
            total_bytes: req.total_bytes,
            downloaded_bytes: 0,
            media_validator: None,
            range_checkpoint: false,
            range_owner: Arc::default(),
            next_chunk_index: 0,
            subtitles: req.subtitles,
            rights: req.rights,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
            last_accessed_ms: now_ms,
            completed_at_ms: None,
        };
        self.jobs.insert(req.id.clone(), job);
        Ok(&self.jobs[&req.id])
    }

    /// Admit an authenticated server grant for the currently active profile.
    /// The response must be bound to that profile, unexpired, and carry a canonical digest.
    pub fn enqueue_grant(
        &mut self,
        id: String,
        grant: contract::play::DownloadGrant,
        active_profile_id: &str,
        now_ms: u64,
    ) -> Result<&DownloadJob, DownloadError> {
        if grant.profile_id.trim().is_empty()
            || grant.profile_id.len() > 256
            || active_profile_id.trim().is_empty()
            || active_profile_id.len() > 256
            || grant.profile_id != active_profile_id
            || grant.expires_at_ms <= now_ms
        {
            return Err(if grant.expires_at_ms <= now_ms {
                DownloadError::Expired
            } else {
                DownloadError::InvalidGrant
            });
        }
        if !valid_sha256_hex(&grant.sha256) {
            return Err(DownloadError::InvalidGrant);
        }
        let job = self.enqueue(
            DownloadRequest {
                id,
                title: grant.title,
                episode: grant.episode,
                media_url: grant.url,
                total_bytes: grant.total_bytes,
                rights: RightsPolicy {
                    downloadable: true,
                    expires_at_ms: Some(grant.expires_at_ms),
                },
                subtitles: Vec::new(),
            },
            now_ms,
        )?;
        let id = job.id.clone();
        let job = self.jobs.get_mut(&id).expect("just enqueued job");
        job.expected_sha256 = Some(grant.sha256);
        job.grant_profile_id = Some(grant.profile_id);
        Ok(&self.jobs[&id])
    }

    fn evict_completed_for(&mut self, needed: u64) {
        while self.available_bytes() < needed {
            let victim = self
                .jobs
                .values()
                .filter(|j| j.state == DownloadState::Completed)
                .min_by_key(|j| (j.last_accessed_ms, j.id.clone()))
                .map(|j| j.id.clone());
            let Some(victim_id) = victim else {
                break;
            };
            self.jobs.remove(&victim_id);
        }
    }

    /// Transition a `Queued` job to `Downloading`.
    pub fn start(&mut self, id: &str, now_ms: u64) -> Result<&DownloadJob, DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if job.state != DownloadState::Queued {
            return Err(DownloadError::InvalidTransition {
                from: job.state,
                action: "start",
            });
        }
        job.state = DownloadState::Downloading;
        job.updated_at_ms = now_ms;
        job.last_accessed_ms = now_ms;
        Ok(&self.jobs[id])
    }

    /// Record `bytes` downloaded for the main media payload.
    pub fn advance_chunk(
        &mut self,
        id: &str,
        bytes: u64,
        now_ms: u64,
    ) -> Result<&DownloadJob, DownloadError> {
        self.record_media(id, bytes, now_ms, false, None)
    }

    fn record_media(
        &mut self,
        id: &str,
        bytes: u64,
        now_ms: u64,
        verified: bool,
        range_validator: Option<StrongEtag>,
    ) -> Result<&DownloadJob, DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if ((job.range_checkpoint || job.media_validator.is_some()) && range_validator.is_none())
            || (job.downloaded_bytes != 0 && verified != (job.next_chunk_index != 0))
        {
            return Err(DownloadError::IntegrityFailure);
        }
        if !matches!(
            job.state,
            DownloadState::Queued | DownloadState::Downloading
        ) {
            return Err(DownloadError::InvalidTransition {
                from: job.state,
                action: "advance_chunk",
            });
        }
        let next = job
            .downloaded_bytes
            .checked_add(bytes)
            .filter(|&v| v <= job.total_bytes)
            .ok_or(DownloadError::ChunkOverflow)?;
        if verified {
            job.next_chunk_index = job
                .next_chunk_index
                .checked_add(1)
                .ok_or(DownloadError::ChunkOverflow)?;
        }
        job.state = DownloadState::Downloading;
        job.downloaded_bytes = next;
        job.range_checkpoint = range_validator.is_some();
        job.media_validator = range_validator;
        job.updated_at_ms = now_ms;
        job.last_accessed_ms = now_ms;
        Ok(&self.jobs[id])
    }

    /// Record `bytes` downloaded for sidecar subtitle track `sub_index`.
    pub fn advance_subtitle_chunk(
        &mut self,
        id: &str,
        sub_index: usize,
        bytes: u64,
        now_ms: u64,
    ) -> Result<&DownloadJob, DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if !matches!(
            job.state,
            DownloadState::Queued | DownloadState::Downloading
        ) {
            return Err(DownloadError::InvalidTransition {
                from: job.state,
                action: "advance_subtitle_chunk",
            });
        }
        let sub = job
            .subtitles
            .get_mut(sub_index)
            .ok_or(DownloadError::InvalidSubtitleIndex)?;
        let next = sub
            .downloaded_bytes
            .checked_add(bytes)
            .filter(|&v| v <= sub.total_bytes)
            .ok_or(DownloadError::ChunkOverflow)?;
        job.state = DownloadState::Downloading;
        sub.downloaded_bytes = next;
        job.updated_at_ms = now_ms;
        job.last_accessed_ms = now_ms;
        Ok(&self.jobs[id])
    }

    /// Pause a `Queued` or `Downloading` job without losing progress.
    pub fn pause(&mut self, id: &str, now_ms: u64) -> Result<&DownloadJob, DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if !matches!(
            job.state,
            DownloadState::Queued | DownloadState::Downloading
        ) {
            return Err(DownloadError::InvalidTransition {
                from: job.state,
                action: "pause",
            });
        }
        job.state = DownloadState::Paused;
        job.updated_at_ms = now_ms;
        job.last_accessed_ms = now_ms;
        Ok(&self.jobs[id])
    }

    /// Resume a `Paused` job back to `Downloading` if rights remain valid.
    pub fn resume(&mut self, id: &str, now_ms: u64) -> Result<&DownloadJob, DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if job.state != DownloadState::Paused {
            return Err(DownloadError::InvalidTransition {
                from: job.state,
                action: "resume",
            });
        }
        job.state = DownloadState::Downloading;
        job.updated_at_ms = now_ms;
        job.last_accessed_ms = now_ms;
        Ok(&self.jobs[id])
    }

    /// Complete a `Downloading` job once 100% of media and sidecar subtitle bytes are present.
    pub fn complete(&mut self, id: &str, now_ms: u64) -> Result<&DownloadJob, DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if job.state != DownloadState::Downloading {
            return Err(DownloadError::InvalidTransition {
                from: job.state,
                action: "complete",
            });
        }
        if !job.all_bytes_transferred() {
            return Err(DownloadError::IncompleteTransfer);
        }
        if job.expected_sha256.is_some() && !job.sha256_verified {
            return Err(DownloadError::IntegrityFailure);
        }
        job.state = DownloadState::Completed;
        job.updated_at_ms = now_ms;
        job.last_accessed_ms = now_ms;
        job.completed_at_ms = Some(now_ms);
        Ok(&self.jobs[id])
    }

    /// Cancel an unfinished job, immediately releasing its storage reservation.
    pub fn cancel(&mut self, id: &str, now_ms: u64) -> Result<&DownloadJob, DownloadError> {
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if job.state.is_terminal() {
            return Err(DownloadError::InvalidTransition {
                from: job.state,
                action: "cancel",
            });
        }
        job.state = DownloadState::Cancelled;
        job.updated_at_ms = now_ms;
        Ok(&self.jobs[id])
    }

    /// Update `last_accessed_ms` on an active or completed job (for LRU ordering).
    pub fn touch(&mut self, id: &str, now_ms: u64) -> Result<(), DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        job.last_accessed_ms = now_ms;
        Ok(())
    }

    /// Mark every expired job as `Expired` (releasing its storage accounting) and return their IDs.
    pub fn purge_expired(&mut self, now_ms: u64) -> Vec<String> {
        let mut expired_ids = Vec::new();
        for job in self.jobs.values_mut() {
            if !matches!(job.state, DownloadState::Cancelled | DownloadState::Expired)
                && job.is_expired(now_ms)
            {
                job.state = DownloadState::Expired;
                job.updated_at_ms = now_ms;
                expired_ids.push(job.id.clone());
            }
        }
        expired_ids
    }

    /// Remove `Cancelled` and `Expired` entries from the in-memory index.
    pub fn prune_terminal(&mut self) -> usize {
        let before = self.jobs.len();
        self.jobs
            .retain(|_, j| !matches!(j.state, DownloadState::Cancelled | DownloadState::Expired));
        before - self.jobs.len()
    }

    fn check_not_expired(&mut self, id: &str, now_ms: u64) -> Result<(), DownloadError> {
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if job.state == DownloadState::Expired {
            return Err(DownloadError::Expired);
        }
        if !matches!(job.state, DownloadState::Cancelled) && job.is_expired(now_ms) {
            job.state = DownloadState::Expired;
            job.updated_at_ms = now_ms;
            return Err(DownloadError::Expired);
        }
        Ok(())
    }
}

#[cfg(any(test, feature = "chunk-integrity"))]
mod integrity;
#[cfg(any(test, feature = "chunk-integrity"))]
pub use integrity::{
    AuthenticatedMediaRange, ChunkEnvelope, ChunkKeyMetadata, Sha256MediaVerifier,
    verify_chunk_integrity,
};
