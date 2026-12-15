//! Authenticated media transfers for storage hosts.
use super::{AcceptedMediaRange, DownloadError, DownloadJob, DownloadStore, MediaRangeError};
use alloc::string::String;
use alloc::sync::Arc;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

impl DownloadStore {
    /// Start a streaming whole-file SHA-256 verifier for a grant-backed job.
    pub fn sha256_verifier(&self, id: &str) -> Result<Sha256MediaVerifier, DownloadError> {
        let job = self.jobs.get(id).ok_or(DownloadError::NotFound)?;
        let expected = job
            .expected_sha256
            .clone()
            .ok_or(DownloadError::IntegrityFailure)?;
        Ok(Sha256MediaVerifier {
            expected,
            hasher: Sha256::new(),
            owner: job.range_owner.clone(),
            expected_bytes: job.total_bytes,
            hashed_bytes: 0,
            overflowed: false,
        })
    }

    /// Mark the grant digest verified after all media bytes have been streamed through verifier.
    pub fn verify_media_sha256(
        &mut self,
        id: &str,
        verifier: Sha256MediaVerifier,
        now_ms: u64,
    ) -> Result<&DownloadJob, DownloadError> {
        self.check_not_expired(id, now_ms)?;
        let job = self.jobs.get_mut(id).ok_or(DownloadError::NotFound)?;
        if job.downloaded_bytes != job.total_bytes
            || !Arc::ptr_eq(&job.range_owner, &verifier.owner)
            || !verifier.finish(
                job.expected_sha256.as_deref().unwrap_or_default(),
                job.total_bytes,
            )
        {
            return Err(DownloadError::IntegrityFailure);
        }
        job.sha256_verified = true;
        job.updated_at_ms = now_ms;
        Ok(&self.jobs[id])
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
        if job.media_validator.is_some() {
            return Err(DownloadError::IntegrityFailure);
        }
        check_chunk(job, envelope, key, payload)?;
        self.record_media(id, payload.len() as u64, now_ms, true, None)
    }

    /// Authenticate a range before the host writes the payload, without advancing the job.
    pub fn authenticate_media_range<'a>(
        &self,
        accepted: AcceptedMediaRange,
        envelope: &ChunkEnvelope,
        key: &[u8; 32],
        payload: &'a [u8],
        now_ms: u64,
    ) -> Result<AuthenticatedMediaRange<'a>, MediaRangeError> {
        let job = self.get(accepted.id()).ok_or(DownloadError::NotFound)?;
        accepted.check(job, payload.len() as u64)?;
        if job.is_expired(now_ms) {
            return Err(DownloadError::Expired.into());
        }
        if job.downloaded_bytes != 0 && job.next_chunk_index == 0 {
            return Err(DownloadError::IntegrityFailure.into());
        }
        check_chunk(job, envelope, key, payload)?;
        Ok(AuthenticatedMediaRange {
            accepted,
            payload,
            index: envelope.chunk_index,
        })
    }

    /// Advance an authenticated transfer after the exact payload has become durable.
    pub fn commit_authenticated_media_range(
        &mut self,
        range: AuthenticatedMediaRange<'_>,
        written_bytes: u64,
        now_ms: u64,
    ) -> Result<&DownloadJob, MediaRangeError> {
        let job = self
            .get(range.accepted.id())
            .ok_or(DownloadError::NotFound)?;
        range.accepted.check(job, written_bytes)?;
        if job.next_chunk_index != range.index {
            return Err(MediaRangeError::StalePlan);
        }
        let (id, validator) = range.accepted.into_parts();
        self.record_media(&id, written_bytes, now_ms, true, Some(validator))
            .map_err(Into::into)
    }
}

/// Incremental SHA-256 verifier for a server-granted media file.
pub struct Sha256MediaVerifier {
    expected: String,
    hasher: Sha256,
    owner: Arc<()>,
    expected_bytes: u64,
    hashed_bytes: u64,
    overflowed: bool,
}

impl Sha256MediaVerifier {
    /// Add the next bytes from the media stream in order.
    pub fn update(&mut self, bytes: &[u8]) {
        self.hasher.update(bytes);
        match self.hashed_bytes.checked_add(bytes.len() as u64) {
            Some(count) => self.hashed_bytes = count,
            None => self.overflowed = true,
        }
    }

    fn finish(self, expected: &str, expected_bytes: u64) -> bool {
        if self.overflowed
            || self.expected_bytes != expected_bytes
            || self.hashed_bytes != expected_bytes
        {
            return false;
        }
        let digest = self.hasher.finalize();
        let mut hex = String::with_capacity(64);
        for byte in digest {
            use core::fmt::Write;
            let _ = write!(&mut hex, "{byte:02x}");
        }
        hex == self.expected && hex == expected
    }
}

fn check_chunk(
    job: &DownloadJob,
    envelope: &ChunkEnvelope,
    key: &[u8; 32],
    payload: &[u8],
) -> Result<(), DownloadError> {
    if envelope.job_id != job.id
        || payload.is_empty()
        || envelope.offset != job.downloaded_bytes
        || envelope.chunk_index != job.next_chunk_index
    {
        return Err(DownloadError::IntegrityFailure);
    }
    verify_chunk_integrity(envelope, key, payload)
}

/// A verified payload and range. The host can write these bytes without copying them or
/// computing the tag a second time when updating the checkpoint.
pub struct AuthenticatedMediaRange<'a> {
    accepted: AcceptedMediaRange,
    payload: &'a [u8],
    index: u64,
}

impl<'a> AuthenticatedMediaRange<'a> {
    #[must_use]
    pub const fn payload(&self) -> &'a [u8] {
        self.payload
    }

    #[must_use]
    pub const fn offset(&self) -> u64 {
        self.accepted.offset()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::{DownloadRequest, RightsPolicy};
    #[test]
    fn chunk_envelope_authenticates_chunks_and_detects_tampering() {
        let meta = ChunkKeyMetadata {
            key_id: "k-1".into(),
            nonce_prefix: [0x11; 16],
        };
        assert_eq!(meta.key_id, "k-1");

        let key = [0x42u8; 32];
        let other_key = [0x43u8; 32];
        let payload = b"0123456789abcdef-video-segment";
        let mut env = ChunkEnvelope::seal("ep-1", &key, 0, 0, meta.nonce_prefix, payload).unwrap();

        // Independent Python hmac.digest vector for the v1 framing.
        assert_eq!(
            env.tag,
            [
                228, 138, 32, 252, 25, 46, 189, 45, 179, 99, 238, 14, 141, 104, 131, 26, 244, 106,
                111, 242, 247, 226, 168, 24, 203, 120, 154, 60, 136, 37, 116, 179
            ]
        );
        verify_chunk_integrity(&env, &key, payload).expect("valid chunk verifies");
        assert_eq!(
            verify_chunk_integrity(&env, &other_key, payload),
            Err(DownloadError::IntegrityFailure)
        );
        assert_eq!(
            ChunkEnvelope::seal("ep-1", &[0u8; 32], 0, 0, meta.nonce_prefix, payload),
            Err(DownloadError::InvalidChunkKey)
        );

        // Payload tampering, length mismatch, chunk swapping, and offset spoofing all fail.
        let mut tampered = *payload;
        tampered[5] ^= 0x01;
        assert_eq!(
            verify_chunk_integrity(&env, &key, &tampered),
            Err(DownloadError::IntegrityFailure)
        );
        assert_eq!(
            verify_chunk_integrity(&env, &key, &payload[..10]),
            Err(DownloadError::IntegrityFailure)
        );

        env.chunk_index = 1;
        assert_eq!(
            verify_chunk_integrity(&env, &key, payload),
            Err(DownloadError::IntegrityFailure)
        );
        env.chunk_index = 0;

        // Integrate with DownloadStore: tampered or cross-job chunks never advance progress.
        let mut store = DownloadStore::new(10_000);
        let req = DownloadRequest {
            id: "ep-1".into(),
            title: contract::TitleKey::parse("movie:42").unwrap(),
            episode: None,
            media_url: "asset".into(),
            total_bytes: 2 * payload.len() as u64,
            rights: RightsPolicy {
                downloadable: true,
                expires_at_ms: Some(100_000),
            },
            subtitles: alloc::vec::Vec::new(),
        };
        store.enqueue(req, 1_000).unwrap();
        store.start("ep-1", 1_100).unwrap();

        assert_eq!(
            store.verify_and_advance_chunk("ep-1", &env, &key, &tampered, 1_200),
            Err(DownloadError::IntegrityFailure)
        );
        assert_eq!(store.get("ep-1").unwrap().downloaded_bytes, 0);

        let wrong_job =
            ChunkEnvelope::seal("ep-2", &key, 0, 0, meta.nonce_prefix, payload).unwrap();
        assert_eq!(
            store.verify_and_advance_chunk("ep-1", &wrong_job, &key, payload, 1_210),
            Err(DownloadError::IntegrityFailure)
        );

        let job = store
            .verify_and_advance_chunk("ep-1", &env, &key, payload, 1_220)
            .unwrap();
        assert_eq!(job.downloaded_bytes, payload.len() as u64);
        let offset = job.downloaded_bytes;
        for (index, start) in [(0, 0), (1, 0), (2, offset), (1, offset + 1)] {
            let invalid =
                ChunkEnvelope::seal("ep-1", &key, index, start, meta.nonce_prefix, payload)
                    .unwrap();
            assert_eq!(
                store.verify_and_advance_chunk("ep-1", &invalid, &key, payload, 1_230),
                Err(DownloadError::IntegrityFailure)
            );
        }
        assert_eq!(
            store.advance_chunk("ep-1", offset, 1_240),
            Err(DownloadError::IntegrityFailure)
        );
        assert_eq!(store.get("ep-1").unwrap().downloaded_bytes, offset);
        let next =
            ChunkEnvelope::seal("ep-1", &key, 1, offset, meta.nonce_prefix, payload).unwrap();
        store
            .verify_and_advance_chunk("ep-1", &next, &key, payload, 1_250)
            .unwrap();
        assert_eq!(store.get("ep-1").unwrap().downloaded_bytes, 2 * offset);
    }
}
