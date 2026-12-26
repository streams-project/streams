//! `contract.v1` player driver conversions.

use contract::driver::{DriverCommand, DriverEvent, KeyDelivery, Track};

use crate::contract as p;
use crate::convert::common::{error_class_in, error_class_out, key_system_in, key_system_out};
use crate::convert::{ConvertError, ProtoWire, map_opt, map_opt_ref, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for Track {
    type Proto = p::Track;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Track {
            id: Some(self.id.clone()),
            lang: self.lang.clone(),
            label: self.label.clone(),
            selected: self.selected,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::track(&wire)?;
        Ok(Self {
            id: req(wire.id, "Track.id")?,
            lang: wire.lang,
            label: wire.label,
            selected: wire.selected,
        })
    }
}

impl ProtoWire for KeyDelivery {
    type Proto = p::KeyDelivery;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::KeyDelivery {
            system: Some(key_system_out(self.system)?),
            path: Some(self.path.clone()),
            headers: self.headers.clone(),
            certificate_path: self.certificate_path.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::key_delivery(&wire)?;
        Ok(Self {
            system: key_system_in(req(wire.system, "KeyDelivery.system")?)?,
            path: req(wire.path, "KeyDelivery.path")?,
            headers: wire.headers,
            certificate_path: wire.certificate_path,
        })
    }
}

impl ProtoWire for DriverCommand {
    type Proto = p::DriverCommand;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        use p::driver_command as pd;
        let op = match self {
            Self::Open {
                url,
                headers,
                start_at_ms,
                generation,
                max_height,
                max_bitrate,
                key,
            } => pd::Op::Open(pd::Open {
                url: Some(url.clone()),
                headers: Some(p::Headers {
                    values: headers.clone(),
                }),
                start_at_ms: Some(*start_at_ms),
                generation: Some(*generation),
                max_height: *max_height,
                max_bitrate: *max_bitrate,
                key: map_opt_ref(key.as_ref(), KeyDelivery::to_proto)?,
            }),
            Self::Play => pd::Op::Play(pd::Play {}),
            Self::Pause => pd::Op::Pause(pd::Pause {}),
            Self::Seek { to_ms } => pd::Op::Seek(pd::Seek {
                to_ms: Some(*to_ms),
            }),
            Self::Rate { percent } => pd::Op::Rate(pd::Rate {
                percent: Some(*percent),
            }),
            Self::Volume { percent } => pd::Op::Volume(pd::Volume {
                percent: Some(*percent),
            }),
            Self::SelectAudio { track } => pd::Op::SelectAudio(pd::SelectAudio {
                track: Some(track.clone()),
            }),
            Self::SelectText { track } => pd::Op::SelectText(pd::SelectText {
                track: track.clone(),
            }),
            Self::Close => pd::Op::Close(pd::Close {}),
            _ => return Err(ConvertError::UnknownEnum("DriverCommand")),
        };
        Ok(p::DriverCommand { op: Some(op) })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        use p::driver_command as pd;
        v::driver_command(&wire)?;
        let Some(op) = wire.op else {
            return Ok(Self::Unknown);
        };
        Ok(match op {
            pd::Op::Open(m) => Self::Open {
                url: req(m.url, "DriverCommand.Open.url")?,
                headers: req(m.headers, "DriverCommand.Open.headers")?.values,
                start_at_ms: req(m.start_at_ms, "DriverCommand.Open.start_at_ms")?,
                generation: req(m.generation, "DriverCommand.Open.generation")?,
                max_height: m.max_height,
                max_bitrate: m.max_bitrate,
                key: map_opt(m.key, KeyDelivery::from_proto)?,
            },
            pd::Op::Play(_) => Self::Play,
            pd::Op::Pause(_) => Self::Pause,
            pd::Op::Seek(m) => Self::Seek {
                to_ms: req(m.to_ms, "DriverCommand.Seek.to_ms")?,
            },
            pd::Op::Rate(m) => Self::Rate {
                percent: req(m.percent, "DriverCommand.Rate.percent")?,
            },
            pd::Op::Volume(m) => Self::Volume {
                percent: req(m.percent, "DriverCommand.Volume.percent")?,
            },
            pd::Op::SelectAudio(m) => Self::SelectAudio {
                track: req(m.track, "DriverCommand.SelectAudio.track")?,
            },
            pd::Op::SelectText(m) => Self::SelectText { track: m.track },
            pd::Op::Close(_) => Self::Close,
        })
    }
}

impl ProtoWire for DriverEvent {
    type Proto = p::DriverEvent;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        use p::driver_event as pd;
        let kind = match self {
            Self::FirstFrame => pd::Kind::FirstFrame(pd::FirstFrame {}),
            Self::Position {
                time_ms,
                duration_ms,
                video_width,
                has_picture,
            } => pd::Kind::Position(pd::Position {
                time_ms: Some(*time_ms),
                duration_ms: *duration_ms,
                video_width: *video_width,
                has_picture: *has_picture,
            }),
            Self::Stalled => pd::Kind::Stalled(pd::Stalled {}),
            Self::Ended => pd::Kind::Ended(pd::Ended {}),
            Self::Tracks { audio, text } => pd::Kind::Tracks(pd::Tracks {
                audio: map_slice(audio, Track::to_proto)?,
                text: map_slice(text, Track::to_proto)?,
            }),
            Self::Error { class } => pd::Kind::Error(pd::ErrorEvent {
                class: Some(error_class_out(*class)?),
            }),
            _ => return Err(ConvertError::UnknownEnum("DriverEvent")),
        };
        Ok(p::DriverEvent { kind: Some(kind) })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        use p::driver_event as pd;
        v::driver_event(&wire)?;
        let Some(kind) = wire.kind else {
            return Ok(Self::Unknown);
        };
        Ok(match kind {
            pd::Kind::FirstFrame(_) => Self::FirstFrame,
            pd::Kind::Position(m) => Self::Position {
                time_ms: req(m.time_ms, "DriverEvent.Position.time_ms")?,
                duration_ms: m.duration_ms,
                video_width: m.video_width,
                has_picture: m.has_picture,
            },
            pd::Kind::Stalled(_) => Self::Stalled,
            pd::Kind::Ended(_) => Self::Ended,
            pd::Kind::Tracks(m) => Self::Tracks {
                audio: map_vec(m.audio, Track::from_proto)?,
                text: map_vec(m.text, Track::from_proto)?,
            },
            pd::Kind::Error(m) => Self::Error {
                class: error_class_in(req(m.class, "DriverEvent.Error.class")?)?,
            },
        })
    }
}
