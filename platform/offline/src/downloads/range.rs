//! Bounded HTTP ranges for direct-file media. Hosts still own transport and durable storage.

use super::{DownloadError, DownloadJob, DownloadState, DownloadStore};
use alloc::sync::Arc;
use alloc::{format, string::String};
use core::fmt;
use serde::{Deserialize, Deserializer, Serialize};

const MAX_ETAG_BYTES: usize = 256;

/// A strong HTTP entity tag, including its quotes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StrongEtag(String);

impl StrongEtag {
    fn parse(value: &str) -> Result<Self, MediaRangeError> {
        let tag = value.strip_prefix('"').and_then(|s| s.strip_suffix('"'));
        if value.len() > MAX_ETAG_BYTES
            || !tag.is_some_and(|s| s.bytes().all(|b| b == b'!' || (b'#'..=b'~').contains(&b)))
        {
            return Err(MediaRangeError::InvalidValidator);
        }
        Ok(Self(value.into()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for StrongEtag {
    fn deserialize<D: Deserializer<'de>>(data: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(data)?)
            .map_err(|_| serde::de::Error::custom("invalid strong ETag"))
    }
}

/// Why a range could not be prepared, accepted, or committed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaRangeError {
    Store(DownloadError),
    InvalidLength,
    MissingValidator,
    InvalidValidator,
    EntityChanged,
    WrongResource,
    UnexpectedStatus(u16),
    EncodedResponse,
    WrongContentRange,
    StalePlan,
}

impl From<DownloadError> for MediaRangeError {
    fn from(error: DownloadError) -> Self {
        Self::Store(error)
    }
}

/// A direct-file request bound to one job and its checkpoint.
pub struct MediaRange {
    id: String,
    url: String,
    owner: Arc<()>,
    start: u64,
    end: u64,
    total: u64,
    validator: Option<StrongEtag>,
}

impl fmt::Debug for MediaRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaRange")
            .field("offset", &self.start)
            .field("length", &self.bytes())
            .finish_non_exhaustive()
    }
}

/// Only the headers the range policy consumes. Hosts must reject ambiguous duplicate headers
/// and disable automatic content decoding, requesting `Accept-Encoding: identity`.
#[derive(Clone, Copy)]
pub struct MediaRangeResponse<'a> {
    pub status: u16,
    pub effective_url: &'a str,
    pub content_range: Option<&'a str>,
    pub etag: Option<&'a str>,
    pub content_encoding: Option<&'a str>,
}

/// Headers matched a plan. The host still has to read exactly the planned bytes and durably
/// commit them before reporting progress. This value is consumed by a commit.
pub struct AcceptedMediaRange {
    plan: MediaRange,
    validator: StrongEtag,
}

impl fmt::Debug for AcceptedMediaRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("AcceptedMediaRange")
            .field(&self.plan)
            .finish()
    }
}

impl MediaRange {
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    #[must_use]
    pub fn range_header(&self) -> String {
        format!("bytes={}-{}", self.start, self.end)
    }

    /// Add `If-Match` on resumed requests, so a changed entity cannot become the next range.
    #[must_use]
    pub fn if_match(&self) -> Option<&str> {
        self.validator.as_ref().map(StrongEtag::as_str)
    }

    #[must_use]
    pub const fn offset(&self) -> u64 {
        self.start
    }

    /// Maximum response body size the transport may read.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.end - self.start + 1
    }

    /// Validate headers before accepting the response body.
    pub fn accept(
        self,
        response: MediaRangeResponse<'_>,
    ) -> Result<AcceptedMediaRange, MediaRangeError> {
        if response.effective_url != self.url {
            return Err(MediaRangeError::WrongResource);
        }
        match response.status {
            412 => return Err(MediaRangeError::EntityChanged),
            206 => {
                if response.content_range.and_then(content_range)
                    != Some((self.start, self.end, self.total))
                {
                    return Err(MediaRangeError::WrongContentRange);
                }
            }
            200 if self.start == 0
                && self.bytes() == self.total
                && response.content_range.is_none() => {}
            other => return Err(MediaRangeError::UnexpectedStatus(other)),
        }
        if response
            .content_encoding
            .is_some_and(|value| !value.eq_ignore_ascii_case("identity"))
        {
            return Err(MediaRangeError::EncodedResponse);
        }
        let validator = StrongEtag::parse(response.etag.ok_or(MediaRangeError::MissingValidator)?)?;
        if self.validator.as_ref().is_some_and(|old| old != &validator) {
            return Err(MediaRangeError::EntityChanged);
        }
        Ok(AcceptedMediaRange {
            plan: self,
            validator,
        })
    }
}

impl AcceptedMediaRange {
    #[must_use]
    pub const fn offset(&self) -> u64 {
        self.plan.offset()
    }

    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.plan.bytes()
    }

    pub(super) fn check(
        &self,
        job: &DownloadJob,
        written_bytes: u64,
    ) -> Result<(), MediaRangeError> {
        if written_bytes != self.bytes() {
            return Err(MediaRangeError::InvalidLength);
        }
        if !Arc::ptr_eq(&job.range_owner, &self.plan.owner)
            || job.media_url != self.plan.url
            || job.total_bytes != self.plan.total
            || job.downloaded_bytes != self.plan.start
            || job.media_validator != self.plan.validator
        {
            return Err(MediaRangeError::StalePlan);
        }
        Ok(())
    }

    pub(super) fn into_parts(self) -> (String, StrongEtag) {
        (self.plan.id, self.validator)
    }

    pub(super) fn id(&self) -> &str {
        &self.plan.id
    }
}

fn content_range(value: &str) -> Option<(u64, u64, u64)> {
    let (unit, value) = value.split_once(' ')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (interval, total) = value.split_once('/')?;
    let (first, last) = interval.split_once('-')?;
    Some((decimal(first)?, decimal(last)?, decimal(total)?))
}

fn decimal(value: &str) -> Option<u64> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

impl DownloadStore {
    /// Plan a bounded GET. A legacy checkpoint with media bytes and no validator needs
    /// reconciliation or a fresh transfer before it can use this policy.
    pub fn plan_media_range(
        &self,
        id: &str,
        max_bytes: u64,
        now_ms: u64,
    ) -> Result<MediaRange, MediaRangeError> {
        let job = self.get(id).ok_or(DownloadError::NotFound)?;
        if !job.rights.downloadable {
            return Err(DownloadError::NotPermitted.into());
        }
        if job.is_expired(now_ms) {
            return Err(DownloadError::Expired.into());
        }
        if !matches!(
            job.state,
            DownloadState::Queued | DownloadState::Downloading
        ) {
            return Err(DownloadError::InvalidTransition {
                from: job.state,
                action: "plan_media_range",
            }
            .into());
        }
        if job.downloaded_bytes != 0 && job.media_validator.is_none() {
            return Err(MediaRangeError::MissingValidator);
        }
        let start = job.downloaded_bytes;
        let len = max_bytes.min(job.total_bytes.saturating_sub(start));
        if len == 0 {
            return Err(MediaRangeError::InvalidLength);
        }
        Ok(MediaRange {
            id: job.id.clone(),
            url: job.media_url.clone(),
            owner: Arc::clone(&job.range_owner),
            start,
            end: start + (len - 1),
            total: job.total_bytes,
            validator: job.media_validator.clone(),
        })
    }

    /// Record a range after the host commits its exact bytes atomically at the planned offset.
    /// An authenticated download must use the authenticated commit method for every chunk.
    pub fn commit_media_range(
        &mut self,
        accepted: AcceptedMediaRange,
        written_bytes: u64,
        now_ms: u64,
    ) -> Result<&DownloadJob, MediaRangeError> {
        accepted.check(
            self.get(accepted.id()).ok_or(DownloadError::NotFound)?,
            written_bytes,
        )?;
        let (id, validator) = accepted.into_parts();
        self.record_media(&id, written_bytes, now_ms, false, Some(validator))
            .map_err(Into::into)
    }
}
