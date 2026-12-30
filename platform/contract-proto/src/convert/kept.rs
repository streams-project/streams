//! `contract.v1` conversions of what a core keeps on its own device (decision 82, D1b).

use contract::command::CommandOp;
use contract::core_msg::DownloadView;
use contract::kept::{KeptCommand, KeptDownload, KeptDownloads, KeptEntry, KeptIndex, KeptSession};

use crate::contract as p;
use crate::convert::{ConvertError, ProtoWire, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for KeptSession {
    type Proto = p::KeptSession;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::KeptSession {
            refresh_token: Some(self.refresh_token.clone()),
            user_id: Some(self.user_id.clone()),
            email: Some(self.email.clone()),
            profile: self.profile.clone(),
            kids: self.kids,
            seen_ms: self.seen_ms,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::kept_session(&wire)?;
        Ok(Self {
            refresh_token: req(wire.refresh_token, "KeptSession.refresh_token")?,
            user_id: req(wire.user_id, "KeptSession.user_id")?,
            email: req(wire.email, "KeptSession.email")?,
            profile: wire.profile,
            kids: wire.kids,
            seen_ms: wire.seen_ms,
        })
    }
}

impl ProtoWire for KeptEntry {
    type Proto = p::KeptEntry;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::KeptEntry {
            store_key: Some(self.store_key.clone()),
            scope: self.scope.clone(),
            ttl_ms: Some(self.ttl_ms),
            stored_mono: Some(self.stored_mono),
            boot: Some(self.boot.clone()),
            etag: self.etag.clone(),
            bytes: Some(self.bytes),
            seq: Some(self.seq),
            stale: self.stale,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::kept_entry(&wire)?;
        Ok(Self {
            store_key: req(wire.store_key, "KeptEntry.store_key")?,
            scope: wire.scope,
            ttl_ms: req(wire.ttl_ms, "KeptEntry.ttl_ms")?,
            stored_mono: req(wire.stored_mono, "KeptEntry.stored_mono")?,
            boot: req(wire.boot, "KeptEntry.boot")?,
            etag: wire.etag,
            bytes: req(wire.bytes, "KeptEntry.bytes")?,
            seq: req(wire.seq, "KeptEntry.seq")?,
            stale: wire.stale,
        })
    }
}

impl ProtoWire for KeptIndex {
    type Proto = p::KeptIndex;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::KeptIndex {
            entries: self
                .entries
                .iter()
                .map(|(key, entry)| Ok((key.clone(), entry.to_proto()?)))
                .collect::<Result<_, ConvertError>>()?,
            cursors: self.cursors.clone(),
            next: self.next,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self {
            entries: wire
                .entries
                .into_iter()
                .map(|(key, entry)| Ok((key, KeptEntry::from_proto(entry)?)))
                .collect::<Result<_, ConvertError>>()?,
            cursors: wire.cursors,
            next: wire.next,
        })
    }
}

impl ProtoWire for KeptCommand {
    type Proto = p::KeptCommand;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::KeptCommand {
            seq: Some(self.seq),
            scope: self.scope.clone(),
            op: Some(self.op.to_proto()?),
            mono_ms: Some(self.mono_ms),
            boot: Some(self.boot.clone()),
        })
    }

    /// `bytes` and `session_only` are the layer's own, never kept: a read command is a stored
    /// one, and the layer counts its bytes as it loads.
    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::kept_command(&wire)?;
        Ok(Self {
            seq: req(wire.seq, "KeptCommand.seq")?,
            scope: wire.scope,
            op: CommandOp::from_proto(req(wire.op, "KeptCommand.op")?)?,
            mono_ms: req(wire.mono_ms, "KeptCommand.mono_ms")?,
            boot: req(wire.boot, "KeptCommand.boot")?,
            bytes: 0,
            session_only: false,
        })
    }
}

impl ProtoWire for KeptDownload {
    type Proto = p::KeptDownload;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::KeptDownload {
            scope: Some(self.scope.clone()),
            item: Some(self.item.to_proto()?),
            sha256: self.sha256.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::kept_download(&wire)?;
        Ok(Self {
            scope: req(wire.scope, "KeptDownload.scope")?,
            item: DownloadView::from_proto(req(wire.item, "KeptDownload.item")?)?,
            sha256: wire.sha256,
        })
    }
}

impl ProtoWire for KeptDownloads {
    type Proto = p::KeptDownloads;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::KeptDownloads {
            items: map_slice(&self.items, KeptDownload::to_proto)?,
            any_network: self.any_network,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self {
            items: map_vec(wire.items, KeptDownload::from_proto)?,
            any_network: wire.any_network,
        })
    }
}
