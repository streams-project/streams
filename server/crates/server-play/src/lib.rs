//! The play gate: eligibility first, then the finder, then one ranking, then the card. Provider
//! names stop here, and video bytes never cross this server.

pub mod drm;
mod finder;
mod gate;
pub mod health;
mod log;
mod marks;
mod rank;
mod saved;
pub mod streams;
pub mod subtitles;

pub use drm::{
    Drm, DrmError, DrmReply, DrmSource, HttpDrm, MAX_CHALLENGE_BYTES, MAX_DRM_BYTES, MemoryDrm,
};

pub use finder::{
    Finder, FinderError, FinderJob, FinderReply, FinderStatus, HttpFinder, InvalidCandidate,
    InvalidationDecision, MemoryFinder, ValidatedInvalidator, canonical_url_key,
    set_default_hedge_ms,
};
pub use finder_open_films::OpenFilms;
pub use gate::{Play, PlayAsk, PlayError};
pub use health::{Health, HostSummary, Tally};
pub use log::{BatchedPlayLog, MemoryPlayLog, PgPlayLog, PlayLog, fold_tallies};
pub use marks::{marks_of, pick_marks, pick_reasons, windows_of};
pub use rank::{
    Viewing, audio_score, host_of, host_penalties_from, keep_for, rank, rank_with_health,
    usable_headers,
};
pub use saved::Saveable;
pub use streams::{
    Claim, MemoryStreamStore, PgStreamStore, STREAM_STALE_S, STREAMS_MAX_DEFAULT, StreamKey,
    StreamStore,
};
pub use subtitles::{
    FoundFile, HttpSubtitles, MemorySubtitles, SubtitleError, SubtitleMeta, SubtitleSource,
    Subtitles,
};
