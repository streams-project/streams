//! Versioned, profile-bound metadata for an app-private download store.

use super::{DownloadJob, DownloadState, DownloadStore, checked_total_bytes};
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

const LEGACY_VERSION: u32 = 1;
const VALIDATED_VERSION: u32 = 2;
const GRANT_VERSION: u32 = 3;
const MAX_JOBS: usize = 512;
const MAX_SUBTITLES_PER_JOB: usize = 32;
const MAX_PROFILE_ID_BYTES: usize = 256;

/// Maximum encoded size of a download metadata snapshot.
pub const MAX_DOWNLOAD_SNAPSHOT_BYTES: usize = 1024 * 1024;

/// Reasons a local download snapshot could not be written or restored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadSnapshotError {
    TooLarge,
    Malformed,
    UnsupportedVersion(u32),
    InvalidProfile,
    ProfileMismatch,
    InvalidJob,
    DuplicateJob,
    QuotaExceeded,
}

#[derive(Deserialize)]
struct SnapshotHeader {
    version: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot<Job> {
    version: u32,
    profile_id: String,
    jobs: Vec<Job>,
}

impl DownloadStore {
    /// Encode metadata to atomically persist under a stable, app-private profile ID.
    ///
    /// The caller owns the media files, subtitle files, and integrity keys. Save the snapshot
    /// only after the byte ranges it describes have become durable.
    pub fn snapshot(&self, profile_id: &str) -> Result<Vec<u8>, DownloadSnapshotError> {
        validate_profile_id(profile_id)?;
        if self.jobs.len() > MAX_JOBS {
            return Err(DownloadSnapshotError::TooLarge);
        }

        // Bound the input to the JSON encoder even if live jobs contain very large strings.
        let mut text_budget = MAX_DOWNLOAD_SNAPSHOT_BYTES - profile_id.len();
        for (id, job) in &self.jobs {
            validate_job(job)?;
            if id != &job.id {
                return Err(DownloadSnapshotError::InvalidJob);
            }
            let text_fields = [job.id.as_str(), job.media_url.as_str()]
                .into_iter()
                .chain(
                    job.subtitles
                        .iter()
                        .flat_map(|track| [track.lang.as_str(), track.url.as_str()]),
                )
                .chain(job.media_validator.as_ref().map(|tag| tag.as_str()));
            let mut text_fields = text_fields.chain(job.grant_profile_id.as_deref());
            text_budget = text_fields
                .try_fold(text_budget, |remaining, field| {
                    remaining.checked_sub(field.len())
                })
                .ok_or(DownloadSnapshotError::TooLarge)?;
        }

        // Do not let a host that predates entity pinning resume this progress as legacy bytes.
        if self.jobs.values().any(|job| {
            job.grant_profile_id
                .as_deref()
                .is_some_and(|grant_profile| grant_profile != profile_id)
        }) {
            return Err(DownloadSnapshotError::ProfileMismatch);
        }
        let version = if self.jobs.values().any(|job| job.grant_profile_id.is_some()) {
            GRANT_VERSION
        } else if self.jobs.values().any(|job| job.media_validator.is_some()) {
            VALIDATED_VERSION
        } else {
            LEGACY_VERSION
        };
        let bytes = serde_json::to_vec(&Snapshot {
            version,
            profile_id: profile_id.into(),
            jobs: self.jobs.values().collect(),
        })
        .map_err(|_| DownloadSnapshotError::Malformed)?;
        if bytes.len() > MAX_DOWNLOAD_SNAPSHOT_BYTES {
            return Err(DownloadSnapshotError::TooLarge);
        }
        Ok(bytes)
    }

    /// Replace this index using a snapshot for the same app-private profile.
    ///
    /// The current store supplies the quota and eviction setting. Expired and cancelled jobs
    /// hold no reservation. Their IDs and any live jobs whose bytes could not be
    /// reconciled are returned for file cleanup. An invalid snapshot leaves the current index intact.
    ///
    /// For each live job, `reconcile_payload` must confirm the checkpointed
    /// media and subtitle bytes belong to the job and are durable, reconciling any uncommitted
    /// tail before reuse. If it returns false, the host must remove that job's files
    /// before restarting it. Interrupted transfers are paused until explicitly resumed.
    pub fn restore_snapshot(
        &mut self,
        profile_id: &str,
        bytes: &[u8],
        now_ms: u64,
        mut reconcile_payload: impl FnMut(&DownloadJob) -> bool,
    ) -> Result<Vec<String>, DownloadSnapshotError> {
        validate_profile_id(profile_id)?;
        if bytes.len() > MAX_DOWNLOAD_SNAPSHOT_BYTES {
            return Err(DownloadSnapshotError::TooLarge);
        }
        let header: SnapshotHeader =
            serde_json::from_slice(bytes).map_err(|_| DownloadSnapshotError::Malformed)?;
        if !matches!(
            header.version,
            LEGACY_VERSION | VALIDATED_VERSION | GRANT_VERSION
        ) {
            return Err(DownloadSnapshotError::UnsupportedVersion(header.version));
        }
        let snapshot: Snapshot<DownloadJob> =
            serde_json::from_slice(bytes).map_err(|_| DownloadSnapshotError::Malformed)?;
        if snapshot.profile_id != profile_id {
            return Err(DownloadSnapshotError::ProfileMismatch);
        }
        if snapshot.jobs.len() > MAX_JOBS {
            return Err(DownloadSnapshotError::TooLarge);
        }

        let mut restored =
            Self::new(self.max_bytes).with_lru_eviction(self.evict_completed_on_pressure);
        for job in snapshot.jobs {
            if snapshot.version == LEGACY_VERSION && job.range_checkpoint {
                return Err(DownloadSnapshotError::InvalidJob);
            }
            if snapshot.version < GRANT_VERSION && job.grant_profile_id.is_some() {
                return Err(DownloadSnapshotError::InvalidJob);
            }
            if job
                .grant_profile_id
                .as_deref()
                .is_some_and(|grant_profile| grant_profile != profile_id)
            {
                return Err(DownloadSnapshotError::ProfileMismatch);
            }
            validate_job(&job)?;
            if restored.jobs.insert(job.id.clone(), job).is_some() {
                return Err(DownloadSnapshotError::DuplicateJob);
            }
        }
        restored.purge_expired(now_ms);
        restored
            .jobs
            .values()
            .try_fold(restored.max_bytes, |remaining, job| {
                remaining.checked_sub(job.reserved_bytes())
            })
            .ok_or(DownloadSnapshotError::QuotaExceeded)?;

        let mut cleanup_ids = Vec::new();
        for job in restored.jobs.values_mut() {
            if !job.state.holds_storage() {
                cleanup_ids.push(job.id.clone());
                continue;
            }
            if !reconcile_payload(job) {
                cleanup_ids.push(job.id.clone());
                job.downloaded_bytes = 0;
                job.next_chunk_index = 0;
                job.media_validator = None;
                job.range_checkpoint = false;
                job.sha256_verified = false;
                for track in &mut job.subtitles {
                    track.downloaded_bytes = 0;
                }
                job.completed_at_ms = None;
                job.state = DownloadState::Paused;
                job.updated_at_ms = now_ms;
            } else if job.state == DownloadState::Downloading {
                job.state = DownloadState::Paused;
                job.updated_at_ms = now_ms;
            }
        }

        *self = restored;
        Ok(cleanup_ids)
    }
}

fn validate_profile_id(profile_id: &str) -> Result<(), DownloadSnapshotError> {
    if profile_id.trim().is_empty() || profile_id.len() > MAX_PROFILE_ID_BYTES {
        return Err(DownloadSnapshotError::InvalidProfile);
    }
    Ok(())
}

fn validate_job(job: &DownloadJob) -> Result<(), DownloadSnapshotError> {
    if job.subtitles.len() > MAX_SUBTITLES_PER_JOB {
        return Err(DownloadSnapshotError::TooLarge);
    }
    if job.id.trim().is_empty()
        || !job.rights.downloadable
        || job.total_bytes == 0
        || job.downloaded_bytes > job.total_bytes
        || job.range_checkpoint != job.media_validator.is_some()
        || job.expected_sha256.as_deref().is_some_and(|hash| {
            hash.len() != 64
                || !hash
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        || (job.grant_profile_id.is_some()
            && (job.expected_sha256.is_none() || job.rights.expires_at_ms.is_none()))
        || (job.expected_sha256.is_some() && job.grant_profile_id.is_none())
        || (job.sha256_verified && job.expected_sha256.is_none())
        || (job.state == DownloadState::Completed
            && job.expected_sha256.is_some()
            && !job.sha256_verified)
        || (job.downloaded_bytes == 0 && job.media_validator.is_some())
        || job.next_chunk_index > job.downloaded_bytes
        || checked_total_bytes(job.total_bytes, &job.subtitles).is_none()
        || job
            .subtitles
            .iter()
            .any(|track| track.downloaded_bytes > track.total_bytes)
    {
        return Err(DownloadSnapshotError::InvalidJob);
    }

    let valid_state = match job.state {
        DownloadState::Completed => job.completed_at_ms.is_some() && job.all_bytes_transferred(),
        DownloadState::Expired => {
            job.rights.expires_at_ms.is_some()
                && (job.completed_at_ms.is_none() || job.all_bytes_transferred())
        }
        DownloadState::Queued => job.completed_at_ms.is_none() && job.downloaded_bytes == 0,
        _ => job.completed_at_ms.is_none(),
    };
    if !valid_state {
        return Err(DownloadSnapshotError::InvalidJob);
    }
    Ok(())
}
