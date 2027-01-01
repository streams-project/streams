//! Play: attempts, subtitles, skip marks and play reports.
//!
//! The server answers addresses only. Video goes straight from the host to the viewer.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::client::CoreMode;
use crate::driver::{ErrorClass, KeyDelivery};
use crate::title::{EpisodeRef, TitleKey};

words! {
    /// How an attempt is played.
    pub enum AttemptKind {
        Hls,
        Dash,
        File,
        Embed,
    }
}

impl AttemptKind {
    /// A direct media file, independent of its container or network address.
    #[must_use]
    pub const fn is_direct_file(self) -> bool {
        matches!(self, Self::File)
    }
}

words! {
    /// Windows of time inside a video.
    pub enum WindowKind {
        Recap,
        Intro,
        Credits,
        AgeCard,
        Cue,
    }
}

words! {
    /// What a play report says happened.
    pub enum PlayEventName {
        FirstFrame,
        Rebuffer,
        Failure,
        Ended,
    }
}

wire! {
    /// Ask to play a title.
    pub struct PlayRequest {
        pub title: TitleKey,
        /// Absent for a film. A series without one plays where this profile is in it, and the
        /// answer names the episode.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
    }

    /// One way to play. Attempts arrive in the order to try, ranked once on the server.
    /// `headers` is required, even when empty, and no provider name is carried.
    pub struct Attempt {
        pub id: String,
        pub url: String,
        pub kind: AttemptKind,
        /// Opaque group. After a failure the core skips other attempts of this group.
        pub group: String,
        /// Headers the player must send, such as Referer, Origin, User-Agent.
        pub headers: BTreeMap<String, String>,
        /// True when the finder fetched and read this address.
        pub verified: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub container: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub codecs: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub height: Option<u32>,
        /// Bits per second the source declares. Absent when nothing read one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub bitrate: Option<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub audio: Vec<String>,
        /// Wall time, ms since 1970, after which the address stops working.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub expires_at_ms: Option<u64>,
        /// Key delivery path for a protected stream. Filled only by the server.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub key: Option<KeyDelivery>,
    }

    /// Age card shown once at the start of play.
    pub struct AgeCard {
        pub label: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub reasons: Vec<String>,
    }

    /// Answer to a play request.
    pub struct PlayAnswer {
        pub play_id: String,
        pub attempts: Vec<Attempt>,
        /// Where to start.
        pub start_at_ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub age_card: Option<AgeCard>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub audio_default: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub subtitle_default: Option<String>,
        /// The next episode in the server's order, across seasons. Absent on the last one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub next_episode: Option<EpisodeRef>,
        /// This profile's setting: the next episode starts by itself at the end of play.
        #[serde(default, skip_serializing_if = "core::ops::Not::not")]
        pub autoplay_next: bool,
        /// Attempts removed by the capability card.
        pub dropped: u32,
        /// True when more attempts may arrive through `/v1/play/{id}/more`.
        pub more: bool,
        /// The episode that plays: the one asked for, or the server's choice when none was. Absent
        /// for a film.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
    }

    /// Late attempts.
    pub struct MoreAttempts {
        pub attempts: Vec<Attempt>,
        pub more: bool,
    }

    /// Request an offline grant for one attempt in a profile-owned play session.
    pub struct DownloadGrantRequest {
        pub attempt_id: String,
    }

    /// Exact, profile-bound authorization for one direct media asset.
    pub struct DownloadGrant {
        pub title: TitleKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
        pub profile_id: String,
        pub url: String,
        pub total_bytes: u64,
        /// SHA-256 digest as 64 lowercase hexadecimal characters.
        pub sha256: String,
        /// Wall time, ms since 1970, when this grant stops authorizing use.
        pub expires_at_ms: u64,
    }

    /// `/v1/titles/{kind}/{id}/download`. For a series it holds for each episode.
    pub struct DownloadOffer {
        /// Absent when this title cannot be downloaded, so no button is drawn.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub total_bytes: Option<u64>,
    }

    /// Ask for a title or an episode to keep on this device. The answer is a `DownloadGrant`.
    pub struct DownloadAsk {
        pub title: TitleKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
    }

    /// One subtitle file of a language, in the order to try.
    pub struct SubtitleFile {
        pub id: String,
        #[serde(default)]
        pub hearing_impaired: bool,
    }

    /// One language.
    pub struct SubtitleLanguage {
        pub lang: String,
        pub label: String,
        pub files: Vec<SubtitleFile>,
    }

    /// `/v1/subtitles`.
    pub struct SubtitleList {
        pub languages: Vec<SubtitleLanguage>,
    }

    /// One cue.
    pub struct Cue {
        pub start_ms: u64,
        pub end_ms: u64,
        pub text: String,
    }

    /// `/v1/subtitles/{file}`. The core checks `last_end_ms` against the driver's duration.
    pub struct SubtitleBody {
        pub cues: Vec<Cue>,
        pub last_end_ms: u64,
    }

    /// A span of a video the host compares to player time. Nothing ticks across the boundary.
    pub struct TimeWindow {
        pub kind: WindowKind,
        pub start_ms: u64,
        pub end_ms: u64,
        /// Where a skip button moves to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub seek_to_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub text: Option<String>,
    }

    /// Ask for skip marks, after first frame, series only.
    pub struct MarksRequest {
        pub attempt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub file: Option<String>,
        pub duration_ms: u64,
        #[serde(default)]
        pub delay_ms: i32,
    }

    /// Skip marks.
    pub struct Marks {
        pub windows: Vec<TimeWindow>,
    }

    /// One thing that happened during play.
    pub struct PlayEvent {
        pub name: PlayEventName,
        pub at_ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub attempt: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub first_frame_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub failure: Option<ErrorClass>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub host: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub rung: Option<CoreMode>,
    }

    /// `/v1/play/{id}/events`.
    pub struct PlayEvents {
        pub events: Vec<PlayEvent>,
    }

    /// `/v1/reports`.
    pub struct Report {
        pub code: String,
        pub build: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub detail: Option<String>,
    }
}
