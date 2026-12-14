//! Permissible offline media download state machine (`no_std` + `alloc`).
//!
//! Enforces explicit media download rights (`RightsPolicy`), chunked media and sidecar subtitle
//! (`.vtt` / `.srt`) progress tracking, pause/resume/cancel/complete transitions, expiry sweeping,
//! and strict storage byte-budget accounting with optional LRU eviction of completed items.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use contract::{EpisodeRef, TitleKey};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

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
    pub state: DownloadState,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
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
    /// Total reserved storage bytes (media + sidecar subtitles) if active or completed, else `0`.
    #[must_use]
    pub fn reserved_bytes(&self) -> u64 {
        if !self.state.holds_storage() {
            return 0;
        }
        let sub_total: u64 = self.subtitles.iter().map(|s| s.total_bytes).sum();
        self.total_bytes.saturating_add(sub_total)
    }

    /// Total bytes downloaded so far across media and sidecar subtitles.
    #[must_use]
    pub fn downloaded_total_bytes(&self) -> u64 {
        let sub_done: u64 = self.subtitles.iter().map(|s| s.downloaded_bytes).sum();
        self.downloaded_bytes.saturating_add(sub_done)
    }

    /// Whole percentage (`0..=100`) of media + subtitles downloaded.
    #[must_use]
    pub fn progress_percent(&self) -> u8 {
        let sub_total: u64 = self.subtitles.iter().map(|s| s.total_bytes).sum();
        let denom = self.total_bytes.saturating_add(sub_total);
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

        let sub_total = req
            .subtitles
            .iter()
            .fold(0u64, |acc, s| acc.saturating_add(s.total_bytes));
        let needed = req.total_bytes.saturating_add(sub_total);

        if needed > self.max_bytes {
            return Err(DownloadError::BudgetExceeded {
                needed,
                available: self.available_bytes(),
            });
        }

        if self.used_bytes().saturating_add(needed) > self.max_bytes {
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
            state: DownloadState::Queued,
            total_bytes: req.total_bytes,
            downloaded_bytes: 0,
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
        self.record_media(id, bytes, now_ms, false)
    }

    fn record_media(
        &mut self,
        id: &str,
        bytes: u64,
        now_ms: u64,
        verified: bool,
    ) -> Result<&DownloadJob, DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if job.downloaded_bytes != 0 && verified != (job.next_chunk_index != 0) {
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

    /// Verify `envelope` against `key` and `payload`, then advance media progress on `id`
    /// only when rights are active and integrity checks pass.
    pub fn verify_and_advance_chunk(
        &mut self,
        id: &str,
        envelope: &ChunkEnvelope,
        key: &[u8; 32],
        payload: &[u8],
        now_ms: u64,
    ) -> Result<&DownloadJob, DownloadError> {
        let job = self.jobs.get(id).ok_or(DownloadError::NotFound)?;
        if envelope.job_id != id
            || payload.is_empty()
            || envelope.offset != job.downloaded_bytes
            || envelope.chunk_index != job.next_chunk_index
        {
            return Err(DownloadError::IntegrityFailure);
        }
        verify_chunk_integrity(envelope, key, payload)?;
        self.record_media(id, payload.len() as u64, now_ms, true)
    }
}

/// Per-job chunk authentication key & base nonce metadata (`no_std`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkKeyMetadata {
    pub key_id: String,
    pub nonce_prefix: [u8; 16],
}

/// Authenticated offline media chunk envelope (`no_std`, HMAC-SHA256).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkEnvelope {
    pub job_id: String,
    pub chunk_index: u64,
    pub offset: u64,
    pub length: u32,
    pub nonce: [u8; 16],
    pub tag: [u8; 32],
}

impl ChunkEnvelope {
    /// Seal a media chunk payload with an HMAC-SHA256 tag bound to `(job_id, chunk_index, offset, nonce, payload)`.
    pub fn seal(
        job_id: impl Into<String>,
        key: &[u8; 32],
        chunk_index: u64,
        offset: u64,
        nonce: [u8; 16],
        payload: &[u8],
    ) -> Result<Self, DownloadError> {
        if key == &[0u8; 32] {
            return Err(DownloadError::InvalidChunkKey);
        }
        let length = u32::try_from(payload.len()).map_err(|_| DownloadError::ChunkOverflow)?;
        let job_id = job_id.into();
        let mut envelope = Self {
            job_id,
            chunk_index,
            offset,
            length,
            nonce,
            tag: [0; 32],
        };
        envelope.tag = chunk_mac(key, &envelope, payload)?
            .finalize()
            .into_bytes()
            .into();
        Ok(envelope)
    }
}

/// Verify an offline [`ChunkEnvelope`] against `key` and `payload` in constant time.
pub fn verify_chunk_integrity(
    envelope: &ChunkEnvelope,
    key: &[u8; 32],
    payload: &[u8],
) -> Result<(), DownloadError> {
    if key == &[0u8; 32] {
        return Err(DownloadError::InvalidChunkKey);
    }
    let Ok(expected_len) = usize::try_from(envelope.length) else {
        return Err(DownloadError::IntegrityFailure);
    };
    if payload.len() != expected_len {
        return Err(DownloadError::IntegrityFailure);
    }
    chunk_mac(key, envelope, payload)?
        .verify_slice(&envelope.tag)
        .map_err(|_| DownloadError::IntegrityFailure)
}

// Stream the v1 envelope into the MAC without allocating or copying the payload.
fn chunk_mac(
    key: &[u8; 32],
    envelope: &ChunkEnvelope,
    payload: &[u8],
) -> Result<Hmac<Sha256>, DownloadError> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(key).map_err(|_| DownloadError::InvalidChunkKey)?;
    let job_len = u32::try_from(envelope.job_id.len()).map_err(|_| DownloadError::ChunkOverflow)?;
    mac.update(b"streams-chunk-v1");
    mac.update(&job_len.to_be_bytes());
    mac.update(envelope.job_id.as_bytes());
    mac.update(&envelope.chunk_index.to_be_bytes());
    mac.update(&envelope.offset.to_be_bytes());
    mac.update(&envelope.length.to_be_bytes());
    mac.update(&envelope.nonce);
    mac.update(payload);
    Ok(mac)
}
