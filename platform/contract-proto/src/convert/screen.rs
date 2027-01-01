//! `contract.v1` screen, tile, title detail, nav, season, and profile gate conversions.

use alloc::boxed::Box;
use contract::error::Notice;
use contract::screen::{
    AgeMark, Badge, CalendarDay, CardArt, Cursor, Episode, GateLine, GateTitle, Image, More, Nav,
    NavItem, ProfileGate, PublicTitles, Resume, Screen, Season, SeasonSummary, Section,
    Suggestions, Tile, TitleDetail,
};
use contract::{EpisodeRef, TitleKey};

use crate::contract as p;
use crate::convert::common::{
    age_tone_in, age_tone_out, badge_kind_in, badge_kind_out, gate_line_kind_in,
    gate_line_kind_out, image_role_in, image_role_out, opt_rating_in, rating_out,
    refresh_trigger_in, refresh_trigger_out, screen_name_in, screen_name_out, section_kind_in,
    section_kind_out, title_kind_in, title_kind_out,
};
use crate::convert::{ConvertError, ProtoWire, map_opt, map_opt_ref, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for Image {
    type Proto = p::Image;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Image {
            role: Some(image_role_out(self.role)?),
            url: Some(self.url.clone()),
            width: self.width,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::image(&wire)?;
        Ok(Self {
            role: image_role_in(req(wire.role, "Image.role")?)?,
            url: req(wire.url, "Image.url")?,
            width: wire.width,
        })
    }
}

impl ProtoWire for Badge {
    type Proto = p::Badge;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Badge {
            kind: Some(badge_kind_out(self.kind)?),
            rank: self.rank,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::badge(&wire)?;
        Ok(Self {
            kind: badge_kind_in(req(wire.kind, "Badge.kind")?)?,
            rank: wire.rank,
        })
    }
}

impl ProtoWire for CardArt {
    type Proto = p::CardArt;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CardArt {
            images: map_slice(&self.images, Image::to_proto)?,
            left: Some(self.left),
            top: Some(self.top),
            wide: Some(self.wide),
            high: Some(self.high),
            white: self.white,
            picture: self.picture.clone(),
            logo: self.logo.clone(),
            picture_widths: self.picture_widths.clone(),
            logo_widths: self.logo_widths.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::card_art(&wire)?;
        Ok(Self {
            images: map_vec(wire.images, Image::from_proto)?,
            left: req(wire.left, "CardArt.left")?,
            top: req(wire.top, "CardArt.top")?,
            wide: req(wire.wide, "CardArt.wide")?,
            high: req(wire.high, "CardArt.high")?,
            white: wire.white,
            picture: wire.picture,
            logo: wire.logo,
            picture_widths: wire.picture_widths,
            logo_widths: wire.logo_widths,
        })
    }
}

impl ProtoWire for Tile {
    type Proto = p::Tile;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Tile {
            title: Some(self.title.to_proto()?),
            name: Some(self.name.clone()),
            images: map_slice(&self.images, Image::to_proto)?,
            badges: map_slice(&self.badges, Badge::to_proto)?,
            tags: self.tags.clone(),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
            percent: self.percent,
            card: map_opt_ref(self.card.as_deref(), CardArt::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::tile(&wire)?;
        Ok(Self {
            title: TitleKey::from_proto(req(wire.title, "Tile.title")?)?,
            name: req(wire.name, "Tile.name")?,
            images: map_vec(wire.images, Image::from_proto)?,
            badges: map_vec(wire.badges, Badge::from_proto)?,
            tags: wire.tags,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
            percent: wire.percent,
            card: map_opt(wire.card, CardArt::from_proto)?.map(Box::new),
        })
    }
}

impl ProtoWire for Section {
    type Proto = p::Section;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Section {
            id: Some(self.id.clone()),
            kind: Some(section_kind_out(self.kind)?),
            title: self.title.clone(),
            tiles: map_slice(&self.tiles, Tile::to_proto)?,
            cursor: self.cursor.as_ref().map(|c| c.0.clone()),
            notice: map_opt_ref(self.notice.as_ref(), Notice::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::section(&wire)?;
        Ok(Self {
            id: req(wire.id, "Section.id")?,
            kind: section_kind_in(req(wire.kind, "Section.kind")?)?,
            title: wire.title,
            tiles: map_vec(wire.tiles, Tile::from_proto)?,
            cursor: wire.cursor.map(Cursor),
            notice: map_opt(wire.notice, Notice::from_proto)?,
        })
    }
}

impl ProtoWire for Screen {
    type Proto = p::Screen;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Screen {
            name: Some(screen_name_out(self.name)?),
            sections: map_slice(&self.sections, Section::to_proto)?,
            ttl_s: Some(self.ttl_s),
            refresh_on: map_slice(&self.refresh_on, |r| refresh_trigger_out(*r))?,
            cursor: self.cursor.as_ref().map(|c| c.0.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::screen(&wire)?;
        Ok(Self {
            name: screen_name_in(req(wire.name, "Screen.name")?)?,
            sections: map_vec(wire.sections, Section::from_proto)?,
            ttl_s: req(wire.ttl_s, "Screen.ttl_s")?,
            refresh_on: map_vec(wire.refresh_on, refresh_trigger_in)?,
            cursor: wire.cursor.map(Cursor),
        })
    }
}

impl ProtoWire for More {
    type Proto = p::More;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::More {
            sections: map_slice(&self.sections, Section::to_proto)?,
            tiles: map_slice(&self.tiles, Tile::to_proto)?,
            cursor: self.cursor.as_ref().map(|c| c.0.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::more(&wire)?;
        Ok(Self {
            sections: map_vec(wire.sections, Section::from_proto)?,
            tiles: map_vec(wire.tiles, Tile::from_proto)?,
            cursor: wire.cursor.map(Cursor),
        })
    }
}

impl ProtoWire for NavItem {
    type Proto = p::NavItem;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::NavItem {
            id: Some(self.id.clone()),
            label: Some(self.label.clone()),
            screen: Some(screen_name_out(self.screen)?),
            genre: self.genre.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::nav_item(&wire)?;
        Ok(Self {
            id: req(wire.id, "NavItem.id")?,
            label: req(wire.label, "NavItem.label")?,
            screen: screen_name_in(req(wire.screen, "NavItem.screen")?)?,
            genre: wire.genre,
        })
    }
}

impl ProtoWire for Nav {
    type Proto = p::Nav;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Nav {
            items: map_slice(&self.items, NavItem::to_proto)?,
            ttl_s: Some(self.ttl_s),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::nav(&wire)?;
        Ok(Self {
            items: map_vec(wire.items, NavItem::from_proto)?,
            ttl_s: req(wire.ttl_s, "Nav.ttl_s")?,
        })
    }
}

impl ProtoWire for Episode {
    type Proto = p::Episode;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Episode {
            number: Some(self.number),
            name: Some(self.name.clone()),
            overview: self.overview.clone(),
            runtime_min: self.runtime_min,
            images: map_slice(&self.images, Image::to_proto)?,
            percent: self.percent,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::episode(&wire)?;
        Ok(Self {
            number: req(wire.number, "Episode.number")?,
            name: req(wire.name, "Episode.name")?,
            overview: wire.overview,
            runtime_min: wire.runtime_min,
            images: map_vec(wire.images, Image::from_proto)?,
            percent: wire.percent,
        })
    }
}

impl ProtoWire for Season {
    type Proto = p::Season;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Season {
            number: Some(self.number),
            name: self.name.clone(),
            episodes: map_slice(&self.episodes, Episode::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::season(&wire)?;
        Ok(Self {
            number: req(wire.number, "Season.number")?,
            name: wire.name,
            episodes: map_vec(wire.episodes, Episode::from_proto)?,
        })
    }
}

impl ProtoWire for SeasonSummary {
    type Proto = p::SeasonSummary;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SeasonSummary {
            number: Some(self.number),
            episode_count: Some(self.episode_count),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::season_summary(&wire)?;
        Ok(Self {
            number: req(wire.number, "SeasonSummary.number")?,
            episode_count: req(wire.episode_count, "SeasonSummary.episode_count")?,
        })
    }
}

impl ProtoWire for AgeMark {
    type Proto = p::AgeMark;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::AgeMark {
            label: Some(self.label.clone()),
            tone: Some(age_tone_out(self.tone)?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::age_mark(&wire)?;
        Ok(Self {
            label: req(wire.label, "AgeMark.label")?,
            tone: age_tone_in(req(wire.tone, "AgeMark.tone")?)?,
        })
    }
}

impl ProtoWire for Resume {
    type Proto = p::Resume;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Resume {
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
            position_s: Some(self.position_s),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::resume(&wire)?;
        Ok(Self {
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
            position_s: req(wire.position_s, "Resume.position_s")?,
        })
    }
}

impl ProtoWire for TitleDetail {
    type Proto = p::TitleDetail;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::TitleDetail {
            title: Some(self.title.to_proto()?),
            name: Some(self.name.clone()),
            overview: self.overview.clone(),
            year: self.year,
            runtime_min: self.runtime_min,
            genres: self.genres.clone(),
            cast: self.cast.clone(),
            made_by: self.made_by.clone(),
            age: map_opt_ref(self.age.as_ref(), AgeMark::to_proto)?,
            images: map_slice(&self.images, Image::to_proto)?,
            seasons: map_slice(&self.seasons, SeasonSummary::to_proto)?,
            more_like_this: map_slice(&self.more_like_this, Tile::to_proto)?,
            in_list: self.in_list,
            rating: self.rating.map(rating_out).transpose()?,
            resume: map_opt_ref(self.resume.as_ref(), Resume::to_proto)?,
            available_from: map_opt_ref(self.available_from.as_ref(), CalendarDay::to_proto)?,
            reminder_set: self.reminder_set,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::title_detail(&wire)?;
        Ok(Self {
            title: TitleKey::from_proto(req(wire.title, "TitleDetail.title")?)?,
            name: req(wire.name, "TitleDetail.name")?,
            overview: wire.overview,
            year: wire.year,
            runtime_min: wire.runtime_min,
            genres: wire.genres,
            cast: wire.cast,
            made_by: wire.made_by,
            age: map_opt(wire.age, AgeMark::from_proto)?,
            images: map_vec(wire.images, Image::from_proto)?,
            seasons: map_vec(wire.seasons, SeasonSummary::from_proto)?,
            more_like_this: map_vec(wire.more_like_this, Tile::from_proto)?,
            in_list: wire.in_list,
            rating: opt_rating_in(wire.rating)?,
            resume: map_opt(wire.resume, Resume::from_proto)?,
            available_from: map_opt(wire.available_from, CalendarDay::from_proto)?,
            reminder_set: wire.reminder_set,
        })
    }
}

impl ProtoWire for Suggestions {
    type Proto = p::Suggestions;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Suggestions {
            items: self.items.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self { items: wire.items })
    }
}

impl ProtoWire for PublicTitles {
    type Proto = p::PublicTitles;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PublicTitles {
            titles: map_slice(&self.titles, TitleDetail::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::public_titles(&wire)?;
        Ok(Self {
            titles: map_vec(wire.titles, TitleDetail::from_proto)?,
        })
    }
}

impl ProtoWire for GateLine {
    type Proto = p::GateLine;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::GateLine {
            kind: Some(gate_line_kind_out(self.kind)?),
            date: map_opt_ref(self.date.as_ref(), CalendarDay::to_proto)?,
            rank: self.rank,
            media: self.media.map(title_kind_out).transpose()?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::gate_line(&wire)?;
        Ok(Self {
            kind: gate_line_kind_in(req(wire.kind, "GateLine.kind")?)?,
            date: map_opt(wire.date, CalendarDay::from_proto)?,
            rank: wire.rank,
            media: wire.media.map(title_kind_in).transpose()?,
        })
    }
}

impl ProtoWire for GateTitle {
    type Proto = p::GateTitle;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::GateTitle {
            tile: Some(self.tile.to_proto()?),
            line: Some(self.line.to_proto()?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::gate_title(&wire)?;
        Ok(Self {
            tile: Tile::from_proto(req(wire.tile, "GateTitle.tile")?)?,
            line: GateLine::from_proto(req(wire.line, "GateTitle.line")?)?,
        })
    }
}

impl ProtoWire for ProfileGate {
    type Proto = p::ProfileGate;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileGate {
            titles: map_slice(&self.titles, GateTitle::to_proto)?,
            ttl_s: Some(self.ttl_s),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::profile_gate(&wire)?;
        Ok(Self {
            titles: map_vec(wire.titles, GateTitle::from_proto)?,
            ttl_s: req(wire.ttl_s, "ProfileGate.ttl_s")?,
        })
    }
}
