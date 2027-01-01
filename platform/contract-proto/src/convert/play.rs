//! `contract.v1` play, subtitle, marks, and report conversions.

use contract::driver::KeyDelivery;
use contract::play::{
    AgeCard, Attempt, Cue, DownloadAsk, DownloadGrant, DownloadGrantRequest, DownloadOffer, Marks,
    MarksRequest, MoreAttempts, PlayAnswer, PlayEvent, PlayEvents, PlayRequest, Report,
    SubtitleBody, SubtitleFile, SubtitleLanguage, SubtitleList, TimeWindow,
};
use contract::{EpisodeRef, TitleKey};

use crate::contract as p;
use crate::convert::common::{
    attempt_kind_in, attempt_kind_out, core_mode_out, error_class_out, opt_core_mode_in,
    opt_error_class_in, play_event_name_in, play_event_name_out, window_kind_in, window_kind_out,
};
use crate::convert::{ConvertError, ProtoWire, map_opt, map_opt_ref, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for PlayRequest {
    type Proto = p::PlayRequest;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PlayRequest {
            title: Some(self.title.to_proto()?),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::play_request(&wire)?;
        Ok(Self {
            title: TitleKey::from_proto(req(wire.title, "PlayRequest.title")?)?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
        })
    }
}

impl ProtoWire for Attempt {
    type Proto = p::Attempt;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Attempt {
            id: Some(self.id.clone()),
            url: Some(self.url.clone()),
            kind: Some(attempt_kind_out(self.kind)?),
            group: Some(self.group.clone()),
            headers: Some(p::Headers {
                values: self.headers.clone(),
            }),
            verified: Some(self.verified),
            container: self.container.clone(),
            codecs: self.codecs.clone(),
            height: self.height,
            audio: self.audio.clone(),
            expires_at_ms: self.expires_at_ms,
            bitrate: self.bitrate,
            key: map_opt_ref(self.key.as_ref(), KeyDelivery::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::attempt(&wire)?;
        Ok(Self {
            id: req(wire.id, "Attempt.id")?,
            url: req(wire.url, "Attempt.url")?,
            kind: attempt_kind_in(req(wire.kind, "Attempt.kind")?)?,
            group: req(wire.group, "Attempt.group")?,
            headers: req(wire.headers, "Attempt.headers")?.values,
            verified: req(wire.verified, "Attempt.verified")?,
            container: wire.container,
            codecs: wire.codecs,
            height: wire.height,
            bitrate: wire.bitrate,
            audio: wire.audio,
            expires_at_ms: wire.expires_at_ms,
            key: map_opt(wire.key, KeyDelivery::from_proto)?,
        })
    }
}

impl ProtoWire for AgeCard {
    type Proto = p::AgeCard;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::AgeCard {
            label: Some(self.label.clone()),
            reasons: self.reasons.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::age_card(&wire)?;
        Ok(Self {
            label: req(wire.label, "AgeCard.label")?,
            reasons: wire.reasons,
        })
    }
}

impl ProtoWire for PlayAnswer {
    type Proto = p::PlayAnswer;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PlayAnswer {
            play_id: Some(self.play_id.clone()),
            attempts: map_slice(&self.attempts, Attempt::to_proto)?,
            start_at_ms: Some(self.start_at_ms),
            age_card: map_opt_ref(self.age_card.as_ref(), AgeCard::to_proto)?,
            audio_default: self.audio_default.clone(),
            subtitle_default: self.subtitle_default.clone(),
            next_episode: map_opt_ref(self.next_episode.as_ref(), EpisodeRef::to_proto)?,
            autoplay_next: self.autoplay_next,
            dropped: Some(self.dropped),
            more: Some(self.more),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::play_answer(&wire)?;
        Ok(Self {
            play_id: req(wire.play_id, "PlayAnswer.play_id")?,
            attempts: map_vec(wire.attempts, Attempt::from_proto)?,
            start_at_ms: req(wire.start_at_ms, "PlayAnswer.start_at_ms")?,
            age_card: map_opt(wire.age_card, AgeCard::from_proto)?,
            audio_default: wire.audio_default,
            subtitle_default: wire.subtitle_default,
            next_episode: map_opt(wire.next_episode, EpisodeRef::from_proto)?,
            autoplay_next: wire.autoplay_next,
            dropped: req(wire.dropped, "PlayAnswer.dropped")?,
            more: req(wire.more, "PlayAnswer.more")?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
        })
    }
}

impl ProtoWire for MoreAttempts {
    type Proto = p::MoreAttempts;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::MoreAttempts {
            attempts: map_slice(&self.attempts, Attempt::to_proto)?,
            more: Some(self.more),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::more_attempts(&wire)?;
        Ok(Self {
            attempts: map_vec(wire.attempts, Attempt::from_proto)?,
            more: req(wire.more, "MoreAttempts.more")?,
        })
    }
}

impl ProtoWire for DownloadOffer {
    type Proto = p::DownloadOffer;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DownloadOffer {
            total_bytes: self.total_bytes,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self {
            total_bytes: wire.total_bytes,
        })
    }
}

impl ProtoWire for DownloadAsk {
    type Proto = p::DownloadAsk;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DownloadAsk {
            title: Some(self.title.to_proto()?),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::download_ask(&wire)?;
        Ok(Self {
            title: TitleKey::from_proto(req(wire.title, "DownloadAsk.title")?)?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
        })
    }
}

impl ProtoWire for DownloadGrantRequest {
    type Proto = p::DownloadGrantRequest;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DownloadGrantRequest {
            attempt_id: Some(self.attempt_id.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::download_grant_request(&wire)?;
        Ok(Self {
            attempt_id: req(wire.attempt_id, "DownloadGrantRequest.attempt_id")?,
        })
    }
}

impl ProtoWire for DownloadGrant {
    type Proto = p::DownloadGrant;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DownloadGrant {
            title: Some(self.title.to_proto()?),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
            profile_id: Some(self.profile_id.clone()),
            url: Some(self.url.clone()),
            total_bytes: Some(self.total_bytes),
            sha256: Some(self.sha256.clone()),
            expires_at_ms: Some(self.expires_at_ms),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::download_grant(&wire)?;
        Ok(Self {
            title: TitleKey::from_proto(req(wire.title, "DownloadGrant.title")?)?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
            profile_id: req(wire.profile_id, "DownloadGrant.profile_id")?,
            url: req(wire.url, "DownloadGrant.url")?,
            total_bytes: req(wire.total_bytes, "DownloadGrant.total_bytes")?,
            sha256: req(wire.sha256, "DownloadGrant.sha256")?,
            expires_at_ms: req(wire.expires_at_ms, "DownloadGrant.expires_at_ms")?,
        })
    }
}

impl ProtoWire for SubtitleFile {
    type Proto = p::SubtitleFile;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SubtitleFile {
            id: Some(self.id.clone()),
            hearing_impaired: self.hearing_impaired,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::subtitle_file(&wire)?;
        Ok(Self {
            id: req(wire.id, "SubtitleFile.id")?,
            hearing_impaired: wire.hearing_impaired,
        })
    }
}

impl ProtoWire for SubtitleLanguage {
    type Proto = p::SubtitleLanguage;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SubtitleLanguage {
            lang: Some(self.lang.clone()),
            label: Some(self.label.clone()),
            files: map_slice(&self.files, SubtitleFile::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::subtitle_language(&wire)?;
        Ok(Self {
            lang: req(wire.lang, "SubtitleLanguage.lang")?,
            label: req(wire.label, "SubtitleLanguage.label")?,
            files: map_vec(wire.files, SubtitleFile::from_proto)?,
        })
    }
}

impl ProtoWire for SubtitleList {
    type Proto = p::SubtitleList;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SubtitleList {
            languages: map_slice(&self.languages, SubtitleLanguage::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::subtitle_list(&wire)?;
        Ok(Self {
            languages: map_vec(wire.languages, SubtitleLanguage::from_proto)?,
        })
    }
}

impl ProtoWire for Cue {
    type Proto = p::Cue;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Cue {
            start_ms: Some(self.start_ms),
            end_ms: Some(self.end_ms),
            text: Some(self.text.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::cue(&wire)?;
        Ok(Self {
            start_ms: req(wire.start_ms, "Cue.start_ms")?,
            end_ms: req(wire.end_ms, "Cue.end_ms")?,
            text: req(wire.text, "Cue.text")?,
        })
    }
}

impl ProtoWire for SubtitleBody {
    type Proto = p::SubtitleBody;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SubtitleBody {
            cues: map_slice(&self.cues, Cue::to_proto)?,
            last_end_ms: Some(self.last_end_ms),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::subtitle_body(&wire)?;
        Ok(Self {
            cues: map_vec(wire.cues, Cue::from_proto)?,
            last_end_ms: req(wire.last_end_ms, "SubtitleBody.last_end_ms")?,
        })
    }
}

impl ProtoWire for TimeWindow {
    type Proto = p::TimeWindow;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::TimeWindow {
            kind: Some(window_kind_out(self.kind)?),
            start_ms: Some(self.start_ms),
            end_ms: Some(self.end_ms),
            seek_to_ms: self.seek_to_ms,
            text: self.text.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::time_window(&wire)?;
        Ok(Self {
            kind: window_kind_in(req(wire.kind, "TimeWindow.kind")?)?,
            start_ms: req(wire.start_ms, "TimeWindow.start_ms")?,
            end_ms: req(wire.end_ms, "TimeWindow.end_ms")?,
            seek_to_ms: wire.seek_to_ms,
            text: wire.text,
        })
    }
}

impl ProtoWire for MarksRequest {
    type Proto = p::MarksRequest;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::MarksRequest {
            attempt: Some(self.attempt.clone()),
            file: self.file.clone(),
            duration_ms: Some(self.duration_ms),
            delay_ms: self.delay_ms,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::marks_request(&wire)?;
        Ok(Self {
            attempt: req(wire.attempt, "MarksRequest.attempt")?,
            file: wire.file,
            duration_ms: req(wire.duration_ms, "MarksRequest.duration_ms")?,
            delay_ms: wire.delay_ms,
        })
    }
}

impl ProtoWire for Marks {
    type Proto = p::Marks;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Marks {
            windows: map_slice(&self.windows, TimeWindow::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::marks(&wire)?;
        Ok(Self {
            windows: map_vec(wire.windows, TimeWindow::from_proto)?,
        })
    }
}

impl ProtoWire for PlayEvent {
    type Proto = p::PlayEvent;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PlayEvent {
            name: Some(play_event_name_out(self.name)?),
            at_ms: Some(self.at_ms),
            attempt: self.attempt.clone(),
            first_frame_ms: self.first_frame_ms,
            failure: self.failure.map(error_class_out).transpose()?,
            host: self.host.clone(),
            rung: self.rung.map(core_mode_out).transpose()?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::play_event(&wire)?;
        Ok(Self {
            name: play_event_name_in(req(wire.name, "PlayEvent.name")?)?,
            at_ms: req(wire.at_ms, "PlayEvent.at_ms")?,
            attempt: wire.attempt,
            first_frame_ms: wire.first_frame_ms,
            failure: opt_error_class_in(wire.failure)?,
            host: wire.host,
            rung: opt_core_mode_in(wire.rung)?,
        })
    }
}

impl ProtoWire for PlayEvents {
    type Proto = p::PlayEvents;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PlayEvents {
            events: map_slice(&self.events, PlayEvent::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::play_events(&wire)?;
        Ok(Self {
            events: map_vec(wire.events, PlayEvent::from_proto)?,
        })
    }
}

impl ProtoWire for Report {
    type Proto = p::Report;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Report {
            code: Some(self.code.clone()),
            build: Some(self.build.clone()),
            detail: self.detail.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::report(&wire)?;
        Ok(Self {
            code: req(wire.code, "Report.code")?,
            build: req(wire.build, "Report.build")?,
            detail: wire.detail,
        })
    }
}
