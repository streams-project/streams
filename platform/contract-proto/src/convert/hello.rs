//! `contract.v1` hello, ready, strings, and language conversions.

use contract::hello::{
    BrandValues, ClassValue, ClientFloor, Features, Hello, Language, LanguageList, Limits,
    MovedAddress, Ready, Rollout, Strings, TextDirection,
};
use contract::version::VersionRange;

use crate::contract as p;
use crate::convert::common::{
    device_class_in, device_class_out, opt_text_direction_in, service_state_in, service_state_out,
    text_direction_out,
};
use crate::convert::{ConvertError, ProtoWire, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for Features {
    type Proto = p::Features;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Features {
            accounts_required: Some(self.accounts_required),
            games: self.games,
            clips: self.clips,
            original_audio: self.original_audio,
            visitor_tier: self.visitor_tier.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self {
            // Non-zero reader default: absent means TRUE (fail closed).
            accounts_required: wire.accounts_required.unwrap_or(true),
            games: wire.games,
            clips: wire.clips,
            original_audio: wire.original_audio,
            visitor_tier: wire.visitor_tier,
        })
    }
}

impl ProtoWire for Limits {
    type Proto = p::Limits;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Limits {
            profiles_max: Some(self.profiles_max),
            profile_name_max: Some(self.profile_name_max),
            pin_digits: Some(self.pin_digits),
            password_min: Some(self.password_min),
            step_up_s: Some(self.step_up_s),
            phone_digits_min: Some(self.phone_digits_min),
            phone_digits_max: Some(self.phone_digits_max),
            blocked_title_max: Some(self.blocked_title_max),
            blocked_titles_max: Some(self.blocked_titles_max),
            name_max: Some(self.name_max),
            handle_min: Some(self.handle_min),
            handle_max: Some(self.handle_max),
            code_digits: Some(self.code_digits),
            code_valid_s: Some(self.code_valid_s),
            command_batch_max: Some(self.command_batch_max),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::limits(&wire)?;
        Ok(Self {
            profiles_max: req(wire.profiles_max, "Limits.profiles_max")?,
            profile_name_max: req(wire.profile_name_max, "Limits.profile_name_max")?,
            pin_digits: req(wire.pin_digits, "Limits.pin_digits")?,
            password_min: req(wire.password_min, "Limits.password_min")?,
            step_up_s: req(wire.step_up_s, "Limits.step_up_s")?,
            phone_digits_min: req(wire.phone_digits_min, "Limits.phone_digits_min")?,
            phone_digits_max: req(wire.phone_digits_max, "Limits.phone_digits_max")?,
            blocked_title_max: req(wire.blocked_title_max, "Limits.blocked_title_max")?,
            blocked_titles_max: req(wire.blocked_titles_max, "Limits.blocked_titles_max")?,
            name_max: req(wire.name_max, "Limits.name_max")?,
            handle_min: req(wire.handle_min, "Limits.handle_min")?,
            handle_max: req(wire.handle_max, "Limits.handle_max")?,
            code_digits: req(wire.code_digits, "Limits.code_digits")?,
            code_valid_s: req(wire.code_valid_s, "Limits.code_valid_s")?,
            command_batch_max: req(wire.command_batch_max, "Limits.command_batch_max")?,
        })
    }
}

impl ProtoWire for ClientFloor {
    type Proto = p::ClientFloor;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ClientFloor {
            class: Some(device_class_out(self.class)?),
            version: Some(self.version.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::client_floor(&wire)?;
        Ok(Self {
            class: device_class_in(req(wire.class, "ClientFloor.class")?)?,
            version: req(wire.version, "ClientFloor.version")?,
        })
    }
}

impl ProtoWire for ClassValue {
    type Proto = p::ClassValue;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ClassValue {
            class: Some(device_class_out(self.class)?),
            value: Some(self.value),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::class_value(&wire)?;
        Ok(Self {
            class: device_class_in(req(wire.class, "ClassValue.class")?)?,
            value: req(wire.value, "ClassValue.value")?,
        })
    }
}

impl ProtoWire for Rollout {
    type Proto = p::Rollout;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Rollout {
            name: Some(self.name.clone()),
            percent: Some(self.percent),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::rollout(&wire)?;
        Ok(Self {
            name: req(wire.name, "Rollout.name")?,
            percent: req(wire.percent, "Rollout.percent")?,
        })
    }
}

impl ProtoWire for MovedAddress {
    type Proto = p::MovedAddress;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::MovedAddress {
            from: Some(self.from.clone()),
            to: Some(self.to.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::moved_address(&wire)?;
        Ok(Self {
            from: req(wire.from, "MovedAddress.from")?,
            to: req(wire.to, "MovedAddress.to")?,
        })
    }
}

impl ProtoWire for BrandValues {
    type Proto = p::BrandValues;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::BrandValues {
            name: Some(self.name.clone()),
            support_email: Some(self.support_email.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::brand_values(&wire)?;
        Ok(Self {
            name: req(wire.name, "BrandValues.name")?,
            support_email: req(wire.support_email, "BrandValues.support_email")?,
        })
    }
}

impl ProtoWire for Hello {
    type Proto = p::Hello;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Hello {
            contract: Some(self.contract.to_proto()?),
            client_min: map_slice(&self.client_min, ClientFloor::to_proto)?,
            features: Some(self.features.to_proto()?),
            limits: Some(self.limits.to_proto()?),
            playback: Some(self.playback),
            killed_builds: self.killed_builds.clone(),
            rollouts: map_slice(&self.rollouts, Rollout::to_proto)?,
            moved: map_slice(&self.moved, MovedAddress::to_proto)?,
            start_deadline_ms: map_slice(&self.start_deadline_ms, ClassValue::to_proto)?,
            brand: Some(self.brand.to_proto()?),
            ttl_s: Some(self.ttl_s),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::hello(&wire)?;
        Ok(Self {
            contract: VersionRange::from_proto(req(wire.contract, "Hello.contract")?)?,
            client_min: map_vec(wire.client_min, ClientFloor::from_proto)?,
            features: Features::from_proto(req(wire.features, "Hello.features")?)?,
            limits: Limits::from_proto(req(wire.limits, "Hello.limits")?)?,
            playback: req(wire.playback, "Hello.playback")?,
            killed_builds: wire.killed_builds,
            rollouts: map_vec(wire.rollouts, Rollout::from_proto)?,
            moved: map_vec(wire.moved, MovedAddress::from_proto)?,
            start_deadline_ms: map_vec(wire.start_deadline_ms, ClassValue::from_proto)?,
            brand: BrandValues::from_proto(req(wire.brand, "Hello.brand")?)?,
            ttl_s: req(wire.ttl_s, "Hello.ttl_s")?,
        })
    }
}

impl ProtoWire for Ready {
    type Proto = p::Ready;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Ready {
            build: Some(self.build.clone()),
            data_hash: Some(self.data_hash.clone()),
            data_age_s: Some(self.data_age_s),
            index: Some(service_state_out(self.index)?),
            finder: Some(service_state_out(self.finder)?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::ready(&wire)?;
        Ok(Self {
            build: req(wire.build, "Ready.build")?,
            data_hash: req(wire.data_hash, "Ready.data_hash")?,
            data_age_s: req(wire.data_age_s, "Ready.data_age_s")?,
            index: service_state_in(req(wire.index, "Ready.index")?)?,
            finder: service_state_in(req(wire.finder, "Ready.finder")?)?,
        })
    }
}

impl ProtoWire for Strings {
    type Proto = p::Strings;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Strings {
            lang: Some(self.lang.clone()),
            dir: Some(text_direction_out(self.dir)?),
            texts: Some(p::TextMap {
                values: self.texts.clone(),
            }),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::strings(&wire)?;
        Ok(Self {
            lang: req(wire.lang, "Strings.lang")?,
            // Non-zero reader default: absent means LTR.
            dir: opt_text_direction_in(wire.dir)?.unwrap_or(TextDirection::Ltr),
            texts: req(wire.texts, "Strings.texts")?.values,
        })
    }
}

impl ProtoWire for Language {
    type Proto = p::Language;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Language {
            code: Some(self.code.clone()),
            name: Some(self.name.clone()),
            dir: Some(text_direction_out(self.dir)?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::language(&wire)?;
        Ok(Self {
            code: req(wire.code, "Language.code")?,
            name: req(wire.name, "Language.name")?,
            // Non-zero reader default: absent means LTR.
            dir: opt_text_direction_in(wire.dir)?.unwrap_or(TextDirection::Ltr),
        })
    }
}

impl ProtoWire for LanguageList {
    type Proto = p::LanguageList;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::LanguageList {
            languages: map_slice(&self.languages, Language::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::language_list(&wire)?;
        Ok(Self {
            languages: map_vec(wire.languages, Language::from_proto)?,
        })
    }
}
