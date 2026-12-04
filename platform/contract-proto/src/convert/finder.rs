//! `contract.v1` finder conversions.

use contract::finder::{FindAnswer, FindRequest, FinderHealth, FoundSource};
use contract::{EpisodeRef, TitleKey};

use crate::contract as p;
use crate::convert::common::{
    attempt_kind_in, attempt_kind_out, cache_scope_out, find_outcome_in, find_outcome_out,
    key_system_out, opt_cache_scope_in, opt_key_system_in, service_state_in, service_state_out,
};
use crate::convert::{ConvertError, ProtoWire, map_opt, map_opt_ref, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for FindRequest {
    type Proto = p::FindRequest;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::FindRequest {
            title: Some(self.title.to_proto()?),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
            name: Some(self.name.clone()),
            year: self.year,
            budget_ms: Some(self.budget_ms),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::find_request(&wire)?;
        Ok(Self {
            title: TitleKey::from_proto(req(wire.title, "FindRequest.title")?)?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
            name: req(wire.name, "FindRequest.name")?,
            year: wire.year,
            budget_ms: req(wire.budget_ms, "FindRequest.budget_ms")?,
        })
    }
}

impl ProtoWire for FoundSource {
    type Proto = p::FoundSource;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::FoundSource {
            url: Some(self.url.clone()),
            kind: Some(attempt_kind_out(self.kind)?),
            group: Some(self.group.clone()),
            headers: Some(p::Headers {
                values: self.headers.clone(),
            }),
            verified: Some(self.verified),
            container: self.container.clone(),
            height: self.height,
            audio: self.audio.clone(),
            key_system: self.key_system.map(key_system_out).transpose()?,
            ttl_s: self.ttl_s,
            cache_scope: self.cache_scope.map(cache_scope_out).transpose()?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::found_source(&wire)?;
        Ok(Self {
            url: req(wire.url, "FoundSource.url")?,
            kind: attempt_kind_in(req(wire.kind, "FoundSource.kind")?)?,
            group: req(wire.group, "FoundSource.group")?,
            headers: req(wire.headers, "FoundSource.headers")?.values,
            verified: req(wire.verified, "FoundSource.verified")?,
            container: wire.container,
            height: wire.height,
            audio: wire.audio,
            key_system: opt_key_system_in(wire.key_system)?,
            ttl_s: wire.ttl_s,
            cache_scope: opt_cache_scope_in(wire.cache_scope)?,
        })
    }
}

impl ProtoWire for FindAnswer {
    type Proto = p::FindAnswer;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::FindAnswer {
            outcome: Some(find_outcome_out(self.outcome)?),
            sources: map_slice(&self.sources, FoundSource::to_proto)?,
            job: self.job.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::find_answer(&wire)?;
        Ok(Self {
            outcome: find_outcome_in(req(wire.outcome, "FindAnswer.outcome")?)?,
            sources: map_vec(wire.sources, FoundSource::from_proto)?,
            job: wire.job,
        })
    }
}

impl ProtoWire for FinderHealth {
    type Proto = p::FinderHealth;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::FinderHealth {
            build: Some(self.build.clone()),
            state: Some(service_state_out(self.state)?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::finder_health(&wire)?;
        Ok(Self {
            build: req(wire.build, "FinderHealth.build")?,
            state: service_state_in(req(wire.state, "FinderHealth.state")?)?,
        })
    }
}
