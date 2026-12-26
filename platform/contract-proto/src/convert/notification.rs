//! `contract.v1` notification conversions.

use contract::notification::{NoticeItem, NotificationCount, NotificationRead, Notifications};
use contract::screen::{CalendarDay, Tile};

use crate::contract as p;
use crate::convert::common::{notice_kind_in, notice_kind_out};
use crate::convert::{ConvertError, ProtoWire, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for NoticeItem {
    type Proto = p::NoticeItem;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::NoticeItem {
            id: Some(self.id.clone()),
            kind: Some(notice_kind_out(self.kind)?),
            tile: Some(self.tile.to_proto()?),
            date: Some(self.date.to_proto()?),
            unread: Some(self.unread),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::notice_item(&wire)?;
        Ok(Self {
            id: req(wire.id, "NoticeItem.id")?,
            kind: notice_kind_in(req(wire.kind, "NoticeItem.kind")?)?,
            tile: Tile::from_proto(req(wire.tile, "NoticeItem.tile")?)?,
            date: CalendarDay::from_proto(req(wire.date, "NoticeItem.date")?)?,
            unread: req(wire.unread, "NoticeItem.unread")?,
        })
    }
}

impl ProtoWire for Notifications {
    type Proto = p::Notifications;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Notifications {
            items: map_slice(&self.items, NoticeItem::to_proto)?,
            cursor: self.cursor.clone(),
            has_more: Some(self.has_more),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::notifications(&wire)?;
        Ok(Self {
            items: map_vec(wire.items, NoticeItem::from_proto)?,
            cursor: wire.cursor,
            has_more: req(wire.has_more, "Notifications.has_more")?,
        })
    }
}

impl ProtoWire for NotificationCount {
    type Proto = p::NotificationCount;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::NotificationCount {
            unread: Some(self.unread),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::notification_count(&wire)?;
        Ok(Self {
            unread: req(wire.unread, "NotificationCount.unread")?,
        })
    }
}

impl ProtoWire for NotificationRead {
    type Proto = p::NotificationRead;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::NotificationRead {
            up_to: Some(self.up_to.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::notification_read(&wire)?;
        Ok(Self {
            up_to: req(wire.up_to, "NotificationRead.up_to")?,
        })
    }
}
