//! Every response type that can hold a title or an image. Wire types are public in the contract,
//! so any crate could fill one in. These wrappers can only be made here, from `Visible`, and the
//! server sends only [`Cleared`] values, so an unchecked title has no way out.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use contract::command::Changes;
use contract::error::Notice;
use contract::play::{AgeCard, Attempt, DownloadGrant, PlayAnswer};
use contract::screen::{
    AgeMark, Badge, Cursor, Episode, GateLine, GateTitle, Image, ImageRole, More, ProfileGate,
    PublicTitles, RefreshTrigger, Screen, ScreenName, Season, SeasonSummary, Section, SectionKind,
    Suggestions, Tile, TitleDetail,
};
use contract::{EpisodeRef, TitleKey, TitleKind};
use serde::Serialize;
use server_domain::catalog::{CardChoice, CatalogItem};

use crate::viewer::Visible;

mod sealed {
    pub trait Sealed {}
}

/// A value that passed the rules and may leave the server.
pub trait Cleared: Serialize + sealed::Sealed {
    /// Underlying contract wire type that may be encoded as JSON or protobuf.
    type Wire: Clone;

    /// The cleared wire value, read only. A page puts it together for the asking.
    fn cleared_wire(&self) -> Cow<'_, Self::Wire>;
}

macro_rules! cleared {
    ($($(#[$meta:meta])* $name:ident($inner:ty);)*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
            #[serde(transparent)]
            pub struct $name($inner);

            impl sealed::Sealed for $name {}
            impl Cleared for $name {
                type Wire = $inner;

                fn cleared_wire(&self) -> Cow<'_, Self::Wire> {
                    Cow::Borrowed(&self.0)
                }
            }

            impl $name {
                /// The wire value, read only.
                #[must_use]
                pub const fn wire(&self) -> &$inner {
                    &self.0
                }

                /// Take the wire value.
                #[must_use]
                pub fn into_inner(self) -> $inner {
                    self.0
                }
            }
        )*
    };
}

cleared! {
    /// A `TitleDetail` of a visible title.
    SafeTitleDetail(TitleDetail);
    /// A `Season` of a visible series.
    SafeSeason(Season);
    /// A `PlayAnswer` for a visible title.
    SafePlayAnswer(PlayAnswer);
    /// A download grant for a visible title.
    SafeDownloadGrant(DownloadGrant);
    /// Suggestions drawn from visible titles.
    SafeSuggestions(Suggestions);
    /// Titles a visitor may look at, each a visible title page.
    SafePublicTitles(PublicTitles);
    /// Titles over the profile chooser, each a visible tile with its line.
    SafeProfileGate(ProfileGate);
    /// `Changes` naming only visible titles.
    SafeChanges(Changes);
}

/// A `Tile` built from a visible title. The same tile stands on the pages of many people, so it is
/// held once however many hold it, together with what was written of it.
#[derive(Clone, Debug)]
pub struct SafeTile(Arc<HeldTile>);

#[derive(Debug)]
struct HeldTile {
    tile: Tile,
    written: OnceLock<Box<[u8]>>,
    /// The same tile as an app that knows no wide cards gets it, and as one that does. Both are
    /// made once for everybody, and hold what was written of them.
    bare: OnceLock<SafeTile>,
    compact: OnceLock<SafeTile>,
}

impl From<Tile> for HeldTile {
    fn from(tile: Tile) -> Self {
        Self {
            tile,
            written: OnceLock::new(),
            bare: OnceLock::new(),
            compact: OnceLock::new(),
        }
    }
}

impl PartialEq for SafeTile {
    fn eq(&self, other: &Self) -> bool {
        self.0.tile == other.0.tile
    }
}

impl Eq for SafeTile {}

impl SafeTile {
    fn of(tile: Tile) -> Self {
        Self(Arc::new(tile.into()))
    }

    /// The wire value, read only.
    #[must_use]
    pub fn wire(&self) -> &Tile {
        &self.0.tile
    }

    /// Take the wire value.
    #[must_use]
    pub fn into_inner(self) -> Tile {
        match Arc::try_unwrap(self.0) {
            Ok(held) => held.tile,
            Err(shared) => shared.tile.clone(),
        }
    }

    /// Drop chosen wide-card artwork for clients that do not ask for it.
    #[must_use]
    pub fn without_card(self) -> Self {
        if self.wire().card.is_none() {
            return self;
        }
        let bare = |tile| Self::of(Tile { card: None, ..tile });
        match Arc::try_unwrap(self.0) {
            Ok(held) => bare(held.tile),
            Err(shared) => shared
                .bare
                .get_or_init(|| bare(shared.tile.clone()))
                .clone(),
        }
    }

    fn for_cards(self, hero: bool) -> Self {
        // A Hero draws no wide card.
        if hero || self.wire().card.is_none() {
            return self.without_card();
        }
        let compact = |tile| Self::of(compact_tile(tile));
        match Arc::try_unwrap(self.0) {
            Ok(held) => compact(held.tile),
            Err(shared) => shared
                .compact
                .get_or_init(|| compact(shared.tile.clone()))
                .clone(),
        }
    }

    /// What `write` makes of the tile, kept for whoever sends it next. One server writes tiles in
    /// one way only.
    ///
    /// # Errors
    /// `write` could not write it.
    pub fn written<E>(&self, write: impl FnOnce(&Tile) -> Result<Vec<u8>, E>) -> Result<&[u8], E> {
        if let Some(written) = self.0.written.get() {
            return Ok(written);
        }
        let written = write(&self.0.tile)?.into_boxed_slice();
        Ok(self.0.written.get_or_init(|| written))
    }
}

/// Compact one tile's chosen wide-card artwork into width templates, dropping duplicate
/// backdrop/logo entries when a poster remains for ranked and narrow fallbacks.
fn compact_tile(mut tile: Tile) -> Tile {
    let Some(card) = tile.card.as_deref() else {
        return tile;
    };
    use contract::screen::{CARD_LOGO_WIDTHS, CARD_PICTURE_WIDTHS};
    let Some((picture, mut picture_widths)) = card_template(&card.images, ImageRole::Backdrop)
    else {
        return tile;
    };
    let Some((logo, mut logo_widths)) = card_template(&card.images, ImageRole::Logo) else {
        return tile;
    };
    if picture_widths == CARD_PICTURE_WIDTHS {
        picture_widths.clear();
    }
    if logo_widths == CARD_LOGO_WIDTHS {
        logo_widths.clear();
    }
    if let Some(card) = tile.card.as_mut() {
        card.images.clear();
        card.picture = Some(picture);
        card.logo = Some(logo);
        card.picture_widths = picture_widths;
        card.logo_widths = logo_widths;
    }
    // The poster still serves the ranked row. With no poster, keep the old fallbacks.
    if tile
        .images
        .iter()
        .any(|image| image.role == ImageRole::Poster)
    {
        tile.images
            .retain(|image| !matches!(image.role, ImageRole::Backdrop | ImageRole::Logo));
    }
    tile
}

/// Collapse the addresses only if they are exact variants of the same file.
fn card_template(images: &[Image], role: ImageRole) -> Option<(String, Vec<u32>)> {
    let mut variants = images.iter().filter(|image| image.role == role);
    let first = variants.next()?;
    let first_width = first.width?;
    let (parent, name) = first.url.rsplit_once('/')?;
    let base = parent.strip_suffix(&format!("/w{first_width}"))?;
    let mut widths = vec![first_width];
    for variant in variants {
        let width = variant.width?;
        if variant.url != format!("{base}/w{width}/{name}") {
            return None;
        }
        widths.push(width);
    }
    widths.sort_unstable();
    widths.dedup();
    Some((format!("{base}/w{{width}}/{name}"), widths))
}

impl Serialize for SafeTile {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.wire().serialize(to)
    }
}

impl sealed::Sealed for SafeTile {}
impl Cleared for SafeTile {
    type Wire = Tile;

    fn cleared_wire(&self) -> Cow<'_, Self::Wire> {
        Cow::Borrowed(self.wire())
    }
}

/// A `Section` of safe tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct SafeSection {
    /// All of it but its tiles.
    head: Section,
    tiles: Vec<SafeTile>,
}

impl SafeSection {
    fn for_cards(mut self) -> Self {
        let hero = self.head.kind == SectionKind::Hero;
        self.tiles = self
            .tiles
            .into_iter()
            .map(|tile| tile.for_cards(hero))
            .collect();
        self
    }

    fn without_cards(mut self) -> Self {
        self.tiles = self.tiles.into_iter().map(SafeTile::without_card).collect();
        self
    }

    /// All of it but its tiles.
    #[must_use]
    pub const fn head(&self) -> &Section {
        &self.head
    }

    #[must_use]
    pub fn tiles(&self) -> &[SafeTile] {
        &self.tiles
    }

    fn whole(&self) -> Section {
        Section {
            tiles: self.tiles.iter().map(|tile| tile.wire().clone()).collect(),
            ..self.head.clone()
        }
    }
}

/// A `Screen` of safe sections.
#[derive(Clone, Debug, PartialEq)]
pub struct SafeScreen {
    /// All of it but its sections.
    head: Screen,
    sections: Vec<SafeSection>,
}

/// A `More` of safe sections or tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct SafeMore {
    /// All of it but its sections and tiles.
    head: More,
    sections: Vec<SafeSection>,
    tiles: Vec<SafeTile>,
}

impl SafeScreen {
    /// The page representation requested by a client that understands compact card artwork.
    #[must_use]
    pub fn for_compact_cards(mut self) -> Self {
        self.sections = self
            .sections
            .into_iter()
            .map(SafeSection::for_cards)
            .collect();
        self
    }

    /// The page representation for clients that do not ask for wide-card artwork.
    #[must_use]
    pub fn without_cards(mut self) -> Self {
        self.sections = self
            .sections
            .into_iter()
            .map(SafeSection::without_cards)
            .collect();
        self
    }

    /// All of it but its sections.
    #[must_use]
    pub const fn head(&self) -> &Screen {
        &self.head
    }

    #[must_use]
    pub fn sections(&self) -> &[SafeSection] {
        &self.sections
    }

    /// The wire value.
    #[must_use]
    pub fn whole(&self) -> Screen {
        Screen {
            sections: self.sections.iter().map(SafeSection::whole).collect(),
            ..self.head.clone()
        }
    }
}

impl SafeMore {
    /// The page representation requested by a client that understands compact card artwork.
    #[must_use]
    pub fn for_compact_cards(mut self) -> Self {
        self.sections = self
            .sections
            .into_iter()
            .map(SafeSection::for_cards)
            .collect();
        self.tiles = self
            .tiles
            .into_iter()
            .map(|tile| tile.for_cards(false))
            .collect();
        self
    }

    /// The pagination representation for clients that do not ask for wide-card artwork.
    #[must_use]
    pub fn without_cards(mut self) -> Self {
        self.sections = self
            .sections
            .into_iter()
            .map(SafeSection::without_cards)
            .collect();
        self.tiles = self.tiles.into_iter().map(SafeTile::without_card).collect();
        self
    }

    /// All of it but its sections and tiles.
    #[must_use]
    pub const fn head(&self) -> &More {
        &self.head
    }

    #[must_use]
    pub fn sections(&self) -> &[SafeSection] {
        &self.sections
    }

    #[must_use]
    pub fn tiles(&self) -> &[SafeTile] {
        &self.tiles
    }

    /// The wire value.
    #[must_use]
    pub fn whole(&self) -> More {
        More {
            sections: self.sections.iter().map(SafeSection::whole).collect(),
            tiles: self.tiles.iter().map(|tile| tile.wire().clone()).collect(),
            ..self.head.clone()
        }
    }
}

macro_rules! cleared_in_parts {
    ($($name:ident($inner:ty);)*) => {
        $(
            impl Serialize for $name {
                fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                    self.whole().serialize(to)
                }
            }

            impl sealed::Sealed for $name {}
            impl Cleared for $name {
                type Wire = $inner;

                fn cleared_wire(&self) -> Cow<'_, Self::Wire> {
                    Cow::Owned(self.whole())
                }
            }
        )*
    };
}

cleared_in_parts! {
    SafeScreen(Screen);
    SafeMore(More);
}

/// Sized image configuration per role (N198 R3.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageSizes {
    pub poster: String,
    pub art: String,
    pub backdrop: String,
    pub still: String,
    pub logo: String,
    pub avatar: String,
    /// The sizes a tile's backdrop is offered in beside its own.
    pub tile: Vec<String>,
}

impl Default for ImageSizes {
    fn default() -> Self {
        Self {
            poster: "w342".to_owned(),
            art: "w1280".to_owned(),
            backdrop: "w1280".to_owned(),
            still: "w300".to_owned(),
            logo: "w500".to_owned(),
            avatar: "w185".to_owned(),
            tile: vec!["w780".to_owned(), "w500".to_owned()],
        }
    }
}

/// The place pictures of one size are under.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    /// The address up to the picture's own name.
    at: String,
    /// How wide they are, when the size says so.
    width: Option<u32>,
}

/// The width a size such as `w500` names.
fn width_of(size: &str) -> Option<u32> {
    size.strip_prefix('w')?.parse().ok()
}

impl Place {
    /// A size under a base address. A base that ends in a size of its own gives that one up.
    fn new(base: &str, size: &str) -> Self {
        let base = base.trim_end_matches('/');
        let base = match base.rsplit_once('/') {
            Some((above, last)) if width_of(last).is_some() => above,
            _ => base,
        };
        Self {
            at: format!("{base}/{size}/"),
            width: width_of(size),
        }
    }

    fn image(&self, role: ImageRole, path: &str) -> Image {
        Image {
            role,
            url: [&self.at, path.trim_start_matches('/')].concat(),
            width: None,
        }
    }
}

/// Wide cards that are worked out while the server runs, for titles the data set chose none for.
pub trait Cards: std::fmt::Debug + Send + Sync {
    /// The card of this title if it is known. It is asked for every tile of a page, so it must
    /// answer at once; one that is not known yet may be there the next time.
    fn card(&self, item: &CatalogItem) -> Option<Arc<CardChoice>>;
}

#[derive(Clone, Debug, Default)]
struct WorkedOut(Option<Arc<dyn Cards>>);

impl PartialEq for WorkedOut {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(one), Some(other)) => Arc::ptr_eq(one, other),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Eq for WorkedOut {}

/// Where images come from. Each deployment sets its own host; with none, images are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Images {
    poster: Option<Place>,
    art: Option<Place>,
    backdrop: Option<Place>,
    still: Option<Place>,
    logo: Option<Place>,
    avatar: Option<Place>,
    other: Option<Place>,
    /// Where a tile's backdrop is narrower than the full one.
    narrower: Vec<Place>,
    /// Raster logo sizes supported by the image host.
    card_logos: Vec<Place>,
    worked_out: WorkedOut,
}

impl Images {
    /// Images under a base address, or none. Each role is served at its configured size:
    /// tile poster w342, art w1280, backdrop w1280, still w300, logo w500, avatar w185 (R3.4).
    #[must_use]
    pub fn new(base: Option<&str>) -> Self {
        Self::with_options(base, None, &ImageSizes::default())
    }

    /// Images under a base address, with an optional separate address for art (`ImageRole::Art`).
    #[must_use]
    pub fn with_art_base(base: Option<&str>, art_base: Option<&str>) -> Self {
        Self::with_options(base, art_base, &ImageSizes::default())
    }

    /// Images under a base address, with optional separate art address and custom role sizes.
    #[must_use]
    pub fn with_options(base: Option<&str>, art_base: Option<&str>, sizes: &ImageSizes) -> Self {
        let under = |size: &str| base.map(|base| Place::new(base, size));
        let backdrop = under(&sizes.backdrop);
        let full = backdrop.as_ref().and_then(|place| place.width);
        Self {
            poster: under(&sizes.poster),
            // An address given for art alone is used as it stands.
            art: art_base.map_or_else(
                || under(&sizes.art),
                |base| {
                    Some(Place {
                        at: format!("{}/", base.trim_end_matches('/')),
                        width: None,
                    })
                },
            ),
            still: under(&sizes.still),
            logo: under(&sizes.logo),
            avatar: under(&sizes.avatar),
            other: under("w780"),
            card_logos: ["w45", "w92", "w154", "w185", "w300", "w500"]
                .iter()
                .filter_map(|size| under(size))
                .collect(),
            narrower: sizes
                .tile
                .iter()
                .filter_map(|size| under(size))
                .filter(|place| place.width.is_some() && place.width < full)
                .collect(),
            backdrop,
            worked_out: WorkedOut::default(),
        }
    }

    /// The same images, with the cards of titles the data set chose none for from here.
    #[must_use]
    pub fn with_cards(mut self, cards: Arc<dyn Cards>) -> Self {
        self.worked_out = WorkedOut(Some(cards));
        self
    }

    /// True when a tile was made without a card and one has been found for its title since. The
    /// tile is then worth making again.
    #[must_use]
    pub fn found_since(&self, title: Visible<'_>, tile: &SafeTile) -> bool {
        tile.wire().card.is_none() && self.card(title.item()).is_some()
    }

    fn image(&self, role: ImageRole, path: Option<&str>) -> Option<Image> {
        let path = path.filter(|path| !path.is_empty())?;
        let place = match role {
            ImageRole::Poster => &self.poster,
            ImageRole::Art => &self.art,
            ImageRole::Backdrop => &self.backdrop,
            ImageRole::Still => &self.still,
            ImageRole::Logo => &self.logo,
            ImageRole::Avatar => &self.avatar,
            _ => &self.other,
        };
        Some(place.as_ref()?.image(role, path))
    }

    /// The picture of one episode, if it has one.
    #[must_use]
    pub fn still(&self, path: Option<&str>) -> Vec<Image> {
        self.image(ImageRole::Still, path).into_iter().collect()
    }

    /// The title's poster with no words on it, if it has one.
    fn art(&self, item: &CatalogItem) -> Option<Image> {
        self.image(ImageRole::Art, item.art_path.as_deref())
    }

    fn of_title(&self, item: &CatalogItem) -> Vec<Image> {
        [
            self.image(ImageRole::Poster, item.poster_path.as_deref()),
            self.image(ImageRole::Backdrop, item.backdrop_path.as_deref()),
            // Drawings are left out: a client shows a picture, and the name stands in for it.
            self.image(
                ImageRole::Logo,
                item.logo_path
                    .as_deref()
                    .filter(|path| !path.ends_with(".svg")),
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn card(&self, item: &CatalogItem) -> Option<Box<contract::screen::CardArt>> {
        let backdrop = self.backdrop.as_ref()?;
        let worked_out;
        let choice = match item.card_art.as_deref() {
            Some(choice) => choice,
            None => {
                worked_out = self.worked_out.0.as_ref()?.card(item)?;
                &*worked_out
            }
        };
        let images = std::iter::once(backdrop)
            .chain(&self.narrower)
            .map(|place| Image {
                width: place.width,
                ..place.image(ImageRole::Backdrop, &choice.picture)
            })
            .chain(self.card_logos.iter().map(|place| Image {
                width: place.width,
                ..place.image(ImageRole::Logo, &choice.logo)
            }))
            .collect();
        let [left, top, wide, high] = choice.at;
        Some(Box::new(contract::screen::CardArt {
            images,
            left,
            top,
            wide,
            high,
            white: choice.white.then_some(true),
            picture: None,
            logo: None,
            picture_widths: Vec::new(),
            logo_widths: Vec::new(),
        }))
    }

    /// The pictures of a tile. A tile is drawn at many sizes, so its backdrop is offered in
    /// several widths. The full one stays first, for a client that takes the first of a role.
    fn of_tile(&self, item: &CatalogItem) -> Vec<Image> {
        let mut images = self.of_title(item);
        let role = ImageRole::Backdrop;
        if self.narrower.is_empty() {
            return images;
        }
        if let Some(full) = images.iter_mut().find(|image| image.role == role)
            && let Some(path) = item.backdrop_path.as_deref()
        {
            full.width = self.backdrop.as_ref().and_then(|place| place.width);
            images.extend(self.narrower.iter().map(|place| Image {
                width: place.width,
                ..place.image(role, path)
            }));
        }
        images
    }
}

/// The wire key of a title.
#[must_use]
pub fn title_key(item: &CatalogItem) -> Option<TitleKey> {
    let kind = if item.media_type == "tv" {
        TitleKind::Tv
    } else {
        TitleKind::Movie
    };
    TitleKey::new(kind, item.title_id).ok()
}

/// What a page adds to a tile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TileExtras {
    pub badges: Vec<Badge>,
    pub tags: Vec<String>,
    pub episode: Option<EpisodeRef>,
    pub percent: Option<u32>,
}

impl SafeTile {
    /// A tile for a visible title.
    #[must_use]
    pub fn new(title: Visible<'_>, images: &Images, extras: TileExtras) -> Option<Self> {
        let item = title.item();
        Some(Self::of(Tile {
            title: title_key(item)?,
            name: item.title.to_string(),
            images: images.of_tile(item),
            badges: extras.badges,
            tags: extras.tags,
            episode: extras.episode,
            percent: extras.percent,
            card: images.card(item),
        }))
    }

    /// The tile with the title's poster with no words on it, for a screen that fills a tall
    /// display. A title with none keeps the pictures it has.
    #[must_use]
    pub fn with_art(self, title: Visible<'_>, images: &Images) -> Self {
        let mut tile = self.into_inner();
        tile.images.extend(images.art(title.item()));
        Self::of(tile)
    }

    /// The tile named as the viewer's language names the title. An empty name keeps the catalog's.
    #[must_use]
    pub fn named(self, name: &str) -> Self {
        if name.trim().is_empty() {
            return self;
        }
        let mut tile = self.into_inner();
        tile.name = name.trim().to_owned();
        Self::of(tile)
    }
}

fn wires(tiles: Vec<SafeTile>) -> Vec<Tile> {
    tiles.into_iter().map(SafeTile::into_inner).collect()
}

impl SafeSection {
    /// A row, hero, grid or ranked section.
    #[must_use]
    pub fn new(
        id: String,
        kind: SectionKind,
        title: Option<String>,
        tiles: Vec<SafeTile>,
        cursor: Option<Cursor>,
    ) -> Self {
        let head = Section {
            id,
            kind,
            title,
            tiles: Vec::new(),
            cursor,
            notice: None,
        };
        Self { head, tiles }
    }

    /// A notice section, which holds no title.
    #[must_use]
    pub fn notice(id: String, notice: Notice) -> Self {
        let head = Section {
            id,
            kind: SectionKind::Notice,
            title: None,
            tiles: Vec::new(),
            cursor: None,
            notice: Some(notice),
        };
        Self {
            head,
            tiles: Vec::new(),
        }
    }
}

impl SafeScreen {
    /// A built page.
    #[must_use]
    pub fn new(
        name: ScreenName,
        sections: Vec<SafeSection>,
        ttl_s: u32,
        refresh_on: Vec<RefreshTrigger>,
        cursor: Option<Cursor>,
    ) -> Self {
        let head = Screen {
            name,
            sections: Vec::new(),
            ttl_s,
            refresh_on,
            cursor,
        };
        Self { head, sections }
    }
}

impl SafeMore {
    /// The next part of a screen or section.
    #[must_use]
    pub fn new(sections: Vec<SafeSection>, tiles: Vec<SafeTile>, cursor: Option<Cursor>) -> Self {
        let head = More {
            sections: Vec::new(),
            tiles: Vec::new(),
            cursor,
        };
        Self {
            head,
            sections,
            tiles,
        }
    }
}

/// Facts of a title page that are not on the title row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DetailExtras {
    pub age: Option<AgeMark>,
    /// Its story in the catalogue's own language, empty when it has none.
    pub story: String,
    pub cast: Vec<String>,
    pub made_by: Vec<String>,
    pub seasons: Vec<SeasonSummary>,
    pub more_like_this: Vec<SafeTile>,
    pub available_from: Option<contract::screen::CalendarDay>,
    pub reminder_set: bool,
}

impl SafeTitleDetail {
    /// The title page of a visible title.
    #[must_use]
    pub fn new(title: Visible<'_>, images: &Images, extras: DetailExtras) -> Option<Self> {
        let item = title.item();
        Some(Self(TitleDetail {
            title: title_key(item)?,
            name: item.title.to_string(),
            overview: (!extras.story.is_empty()).then_some(extras.story),
            year: item.release_year.and_then(|year| u32::try_from(year).ok()),
            runtime_min: (item.runtime > 0).then_some(item.runtime),
            genres: item.genres.to_strings(),
            cast: extras.cast,
            made_by: extras.made_by,
            age: extras.age,
            images: images.of_title(item),
            seasons: extras.seasons,
            more_like_this: wires(extras.more_like_this),
            in_list: false,
            rating: None,
            resume: None,
            available_from: extras.available_from,
            reminder_set: extras.reminder_set,
        }))
    }

    /// The title page in the viewer's language: its name and story where a translation has them
    /// (empty keeps the catalog's English), its genres as the language names them, and the titles
    /// of More Like This named by `name_of`.
    #[must_use]
    pub fn speaking(
        mut self,
        name: &str,
        overview: &str,
        genre: impl Fn(&str) -> String,
        name_of: impl Fn(&TitleKey) -> Option<String>,
    ) -> Self {
        if !name.trim().is_empty() {
            self.0.name = name.trim().to_owned();
        }
        if !overview.trim().is_empty() {
            self.0.overview = Some(overview.trim().to_owned());
        }
        self.0.genres = self.0.genres.iter().map(|g| genre(g)).collect();
        for tile in &mut self.0.more_like_this {
            if let Some(name) = name_of(&tile.title).filter(|name| !name.trim().is_empty()) {
                tile.name = name;
            }
        }
        self
    }

    /// Names the seasons a series has.
    #[must_use]
    pub fn with_seasons(mut self, seasons: Vec<SeasonSummary>) -> Self {
        self.0.seasons = seasons;
        self
    }

    /// Says whether this profile has saved the title.
    #[must_use]
    pub fn saved(mut self, in_list: bool) -> Self {
        self.0.in_list = in_list;
        self
    }

    /// Adds where this profile left off.
    #[must_use]
    pub fn resuming(mut self, resume: Option<contract::screen::Resume>) -> Self {
        self.0.resume = resume;
        self
    }

    /// Adds what this profile said about the title.
    #[must_use]
    pub fn rated(mut self, rating: Option<contract::Rating>) -> Self {
        self.0.rating = rating;
        self
    }

    /// Says when this title becomes available.
    #[must_use]
    pub fn coming(mut self, day: Option<contract::screen::CalendarDay>) -> Self {
        self.0.available_from = day;
        self
    }

    /// Says whether this profile set a reminder.
    #[must_use]
    pub fn reminded(mut self, reminded: bool) -> Self {
        self.0.reminder_set = reminded;
        self
    }

    /// Adds pictures of the title's own episodes, after its other pictures.
    #[must_use]
    pub fn with_stills(mut self, stills: Vec<Image>) -> Self {
        self.0.images.extend(
            stills
                .into_iter()
                .filter(|image| image.role == ImageRole::Still),
        );
        self
    }

    /// Compact More Like This tiles for clients that ask for compact wide-card artwork.
    #[must_use]
    pub fn for_compact_cards(mut self) -> Self {
        self.0.more_like_this = self
            .0
            .more_like_this
            .into_iter()
            .map(compact_tile)
            .collect();
        self
    }

    /// Strip chosen wide-card artwork from More Like This tiles for older and non-wide-card clients.
    #[must_use]
    pub fn without_cards(mut self) -> Self {
        for tile in &mut self.0.more_like_this {
            tile.card = None;
        }
        self
    }
}

impl SafePublicTitles {
    /// A list of visible title pages, in their order.
    #[must_use]
    pub fn new(titles: Vec<SafeTitleDetail>) -> Self {
        Self(PublicTitles {
            titles: titles.into_iter().map(|title| title.0).collect(),
        })
    }
}

impl SafeProfileGate {
    /// Visible tiles with their lines, in their order.
    #[must_use]
    pub fn new(titles: Vec<(SafeTile, GateLine)>, ttl_s: u32) -> Self {
        Self(ProfileGate {
            titles: titles
                .into_iter()
                .map(|(tile, line)| GateTitle {
                    tile: tile.without_card().into_inner(),
                    line,
                })
                .collect(),
            ttl_s,
        })
    }
}

impl SafeSeason {
    /// One season of a visible series.
    #[must_use]
    pub fn new(
        _series: Visible<'_>,
        number: u32,
        name: Option<String>,
        episodes: Vec<Episode>,
    ) -> Self {
        Self(Season {
            number,
            name,
            episodes,
        })
    }
}

/// The parts of a play answer that are not attempts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayExtras {
    pub play_id: String,
    pub start_at_ms: u64,
    pub age_card: Option<AgeCard>,
    pub audio_default: Option<String>,
    pub subtitle_default: Option<String>,
    pub next_episode: Option<EpisodeRef>,
    pub autoplay_next: bool,
    pub dropped: u32,
    pub more: bool,
    pub episode: Option<EpisodeRef>,
}

impl SafePlayAnswer {
    /// A play answer for a title that passed the gate.
    #[must_use]
    pub fn new(_title: Visible<'_>, attempts: Vec<Attempt>, extras: PlayExtras) -> Self {
        Self(PlayAnswer {
            play_id: extras.play_id,
            attempts,
            start_at_ms: extras.start_at_ms,
            age_card: extras.age_card,
            audio_default: extras.audio_default,
            subtitle_default: extras.subtitle_default,
            next_episode: extras.next_episode,
            autoplay_next: extras.autoplay_next,
            dropped: extras.dropped,
            more: extras.more,
            episode: extras.episode,
        })
    }
}

impl SafeDownloadGrant {
    /// Bind a grant to the title that passed the viewer's rules.
    #[must_use]
    pub fn new(title: Visible<'_>, grant: DownloadGrant) -> Option<Self> {
        (title_key(title.item()) == Some(grant.title)).then_some(Self(grant))
    }
}

impl SafeSuggestions {
    /// Names of visible titles.
    #[must_use]
    pub fn new(titles: &[Visible<'_>]) -> Self {
        Self(Suggestions {
            items: titles
                .iter()
                .map(|title| title.item().title.to_string())
                .collect(),
        })
    }
}

impl SafeChanges {
    /// Changes that passed a filter. The `keep` closure lives in the pages crate and holds the
    /// viewer; history changes name no title.
    #[must_use]
    pub fn new(mut changes: Changes, keep: impl Fn(&TitleKey) -> bool) -> Self {
        use contract::command::Change;
        changes.changes.retain(|change| match change {
            Change::Title { title, .. } | Change::Hidden { title } => keep(title),
            Change::Progress { state } => keep(&state.title),
            _ => true,
        });
        Self(changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_resolves_art_size_from_poster_base() {
        let images = Images::new(Some("https://images.example/t/p/w780"));
        let poster = images.image(ImageRole::Poster, Some("/p.jpg")).unwrap();
        assert_eq!(poster.url, "https://images.example/t/p/w342/p.jpg");
        let art = images.image(ImageRole::Art, Some("/art.jpg")).unwrap();
        assert_eq!(art.url, "https://images.example/t/p/w1280/art.jpg");
    }

    #[test]
    fn art_resolves_explicit_art_base() {
        let images = Images::with_art_base(
            Some("https://images.example/t/w780"),
            Some("https://custom.example/w1280"),
        );
        let poster = images.image(ImageRole::Poster, Some("/p.jpg")).unwrap();
        assert_eq!(poster.url, "https://images.example/t/w342/p.jpg");
        let art = images.image(ImageRole::Art, Some("/art.jpg")).unwrap();
        assert_eq!(art.url, "https://custom.example/w1280/art.jpg");
    }

    #[test]
    fn art_falls_back_to_base_without_replacement() {
        let images = Images::new(Some("https://images.example/t"));
        let art = images.image(ImageRole::Art, Some("/art.jpg")).unwrap();
        assert_eq!(art.url, "https://images.example/t/w1280/art.jpg");
    }

    #[test]
    fn a_tile_offers_its_backdrop_in_several_widths_and_the_full_one_first() {
        let item = CatalogItem {
            backdrop_path: Some("/b.jpg".into()),
            poster_path: Some("/p.jpg".into()),
            ..crate::eligibility::tests::item(&[], &[], false, 0)
        };
        let of = |sizes: &ImageSizes| {
            let images = Images::with_options(Some("https://images.example/t"), None, sizes);
            let tile = images.of_tile(&item).into_iter();
            tile.filter(|image| image.role == ImageRole::Backdrop)
                .map(|image| (image.width, image.url))
                .collect::<Vec<_>>()
        };
        let at = |size: &str| format!("https://images.example/t/{size}/b.jpg");
        assert_eq!(
            of(&ImageSizes::default()),
            [
                (Some(1280), at("w1280")),
                (Some(780), at("w780")),
                (Some(500), at("w500")),
            ]
        );
        let narrow = ImageSizes {
            backdrop: String::from("w780"),
            ..ImageSizes::default()
        };
        assert_eq!(
            of(&narrow),
            [(Some(780), at("w780")), (Some(500), at("w500"))]
        );
        let one = ImageSizes {
            tile: Vec::new(),
            ..ImageSizes::default()
        };
        assert_eq!(of(&one), [(None, at("w1280"))]);
        assert!(Images::new(None).of_tile(&item).is_empty());
    }

    #[test]
    fn images_per_role_resolve_correct_sizes() {
        let images = Images::new(Some("https://images.example/t/p"));
        let poster = images.image(ImageRole::Poster, Some("/p.jpg")).unwrap();
        assert_eq!(poster.url, "https://images.example/t/p/w342/p.jpg");
        let backdrop = images.image(ImageRole::Backdrop, Some("/b.jpg")).unwrap();
        assert_eq!(backdrop.url, "https://images.example/t/p/w1280/b.jpg");
        let still = images.image(ImageRole::Still, Some("/s.jpg")).unwrap();
        assert_eq!(still.url, "https://images.example/t/p/w300/s.jpg");
        let logo = images.image(ImageRole::Logo, Some("/l.png")).unwrap();
        assert_eq!(logo.url, "https://images.example/t/p/w500/l.png");
        let avatar = images.image(ImageRole::Avatar, Some("/a.jpg")).unwrap();
        assert_eq!(avatar.url, "https://images.example/t/p/w185/a.jpg");
        let art = images.image(ImageRole::Art, Some("/art.jpg")).unwrap();
        assert_eq!(art.url, "https://images.example/t/p/w1280/art.jpg");
    }

    fn tile_with_a_card() -> SafeTile {
        use server_domain::catalog::CardChoice;
        let images = Images::new(Some("https://images.example/t/p"));
        let item = CatalogItem {
            poster_path: Some("/poster.jpg".into()),
            backdrop_path: Some("/back.jpg".into()),
            logo_path: Some("/logo.png".into()),
            card_art: Some(Box::new(CardChoice {
                picture: "/clean.jpg".into(),
                logo: "/wordmark.png".into(),
                at: [120, 480, 320, 210],
                white: true,
            })),
            ..crate::eligibility::tests::item(&[], &[], false, 0)
        };
        SafeTile::of(Tile {
            title: TitleKey::new(TitleKind::Movie, 42).unwrap(),
            name: String::from("Pilot"),
            images: images.of_tile(&item),
            badges: Vec::new(),
            tags: Vec::new(),
            episode: None,
            percent: None,
            card: images.card(&item),
        })
    }

    /// Everybody's pages hold the same tile, so what is made of it for one app is there for the
    /// next page that needs it.
    #[test]
    fn each_form_of_a_shared_tile_is_made_and_written_once() {
        let held = tile_with_a_card();
        let mut written = 0;
        for _ in 0..3 {
            let tile = || held.clone();
            for form in [
                tile().without_card(),
                tile().for_cards(false),
                tile().for_cards(true),
            ] {
                form.written(|_| {
                    written += 1;
                    Ok::<_, ()>(vec![1])
                })
                .unwrap();
            }
        }
        assert_eq!(written, 2, "bare, which a Hero is too, and compact");
        assert!(held.wire().card.is_some(), "the shared one is as it was");
    }

    #[test]
    fn compact_cards_template_urls_drop_hero_choices_and_without_cards_strips_all() {
        let tile = tile_with_a_card();
        let page = SafeScreen::new(
            ScreenName::Home,
            vec![
                SafeSection::new(
                    String::from("hero"),
                    SectionKind::Hero,
                    None,
                    vec![tile.clone()],
                    None,
                ),
                SafeSection::new(
                    String::from("row"),
                    SectionKind::Row,
                    Some(String::from("Row")),
                    vec![tile],
                    None,
                ),
            ],
            60,
            Vec::new(),
            None,
        );

        let compact = page.clone().for_compact_cards().whole();
        let hero_tile = &compact.sections[0].tiles[0];
        assert!(hero_tile.card.is_none(), "hero never needs wide-card art");
        assert!(
            hero_tile
                .images
                .iter()
                .any(|img| img.role == ImageRole::Backdrop),
            "hero keeps its backdrop"
        );
        let row_tile = &compact.sections[1].tiles[0];
        let card = row_tile.card.as_deref().expect("compact card");
        assert!(card.images.is_empty());
        assert_eq!(
            card.picture.as_deref(),
            Some("https://images.example/t/p/w{width}/clean.jpg")
        );
        assert_eq!(
            card.logo.as_deref(),
            Some("https://images.example/t/p/w{width}/wordmark.png")
        );
        assert!(card.picture_widths.is_empty(), "standard widths omitted");
        assert!(card.logo_widths.is_empty(), "standard widths omitted");
        assert_eq!(
            row_tile
                .images
                .iter()
                .map(|img| img.role)
                .collect::<Vec<_>>(),
            vec![ImageRole::Poster]
        );

        let legacy = page.without_cards().whole();
        assert!(
            legacy
                .sections
                .iter()
                .flat_map(|section| &section.tiles)
                .all(|tile| tile.card.is_none()),
            "older clients receive no card object"
        );
        assert_eq!(
            legacy.sections[1].tiles[0].images.len(),
            5,
            "older clients keep poster, three backdrop widths and logo"
        );
    }
}
