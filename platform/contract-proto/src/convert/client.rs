//! `contract.v1.CapabilityCard` conversions.

use contract::client::CapabilityCard;

use crate::contract as p;
use crate::convert::common::{
    attempt_kind_in, attempt_kind_out, device_class_in, device_class_out, form_in, form_out,
    input_kind_in, input_kind_out, key_system_in, key_system_out, section_kind_in,
    section_kind_out,
};
use crate::convert::{ConvertError, ProtoWire, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for CapabilityCard {
    type Proto = p::CapabilityCard;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CapabilityCard {
            app: Some(self.app.clone()),
            version: Some(self.version.clone()),
            class: Some(device_class_out(self.class)?),
            form: Some(form_out(self.form)?),
            os: Some(self.os.clone()),
            os_version: Some(self.os_version.clone()),
            screen_width: Some(self.screen_width),
            screen_height: Some(self.screen_height),
            section_kinds: map_slice(&self.section_kinds, |k| section_kind_out(*k))?,
            attempt_kinds: map_slice(&self.attempt_kinds, |k| attempt_kind_out(*k))?,
            containers: self.containers.clone(),
            codecs: self.codecs.clone(),
            max_height: Some(self.max_height),
            adaptive: Some(self.adaptive),
            media_headers: self.media_headers.clone(),
            reports_picture: Some(self.reports_picture),
            side_subtitles: Some(self.side_subtitles),
            secret_store: Some(self.secret_store),
            storage_bytes: Some(self.storage_bytes),
            input: map_slice(&self.input, |k| input_kind_out(*k))?,
            languages: self.languages.clone(),
            key_systems: map_slice(&self.key_systems, |k| key_system_out(*k))?,
            secure_max_height: self.secure_max_height,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::capability_card(&wire)?;
        Ok(Self {
            app: req(wire.app, "CapabilityCard.app")?,
            version: req(wire.version, "CapabilityCard.version")?,
            class: device_class_in(req(wire.class, "CapabilityCard.class")?)?,
            form: form_in(req(wire.form, "CapabilityCard.form")?)?,
            os: req(wire.os, "CapabilityCard.os")?,
            os_version: req(wire.os_version, "CapabilityCard.os_version")?,
            screen_width: req(wire.screen_width, "CapabilityCard.screen_width")?,
            screen_height: req(wire.screen_height, "CapabilityCard.screen_height")?,
            section_kinds: map_vec(wire.section_kinds, section_kind_in)?,
            attempt_kinds: map_vec(wire.attempt_kinds, attempt_kind_in)?,
            containers: wire.containers,
            codecs: wire.codecs,
            max_height: req(wire.max_height, "CapabilityCard.max_height")?,
            key_systems: map_vec(wire.key_systems, key_system_in)?,
            secure_max_height: wire.secure_max_height,
            adaptive: req(wire.adaptive, "CapabilityCard.adaptive")?,
            media_headers: wire.media_headers,
            reports_picture: req(wire.reports_picture, "CapabilityCard.reports_picture")?,
            side_subtitles: req(wire.side_subtitles, "CapabilityCard.side_subtitles")?,
            secret_store: req(wire.secret_store, "CapabilityCard.secret_store")?,
            storage_bytes: req(wire.storage_bytes, "CapabilityCard.storage_bytes")?,
            input: map_vec(wire.input, input_kind_in)?,
            languages: wire.languages,
        })
    }
}
