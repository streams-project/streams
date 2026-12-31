//! Pages. The server decides what appears and in what order; the device decides how it looks.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::Notice;
use crate::title::{EpisodeRef, Rating, TitleKey, TitleKind};

/// An opaque position in a list. Clients hand it back and never read it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Cursor(pub String);

words! {
    /// The screens the server builds.
    pub enum ScreenName as "kebab-case" {
        Home,
        Films,
        Series,
        Genre,
        New,
        MyList,
        /// The viewer's own page: what they are watching, saved and liked.
        Mine,
        Kids,
        Search,
        Notifications,
        Activity,
        Games,
        Clips,
        Language,
        /// Help. Its text comes from the help routes, so it has no page of rows.
        Help,
        /// The viewer's settings, which also have no page of rows.
        Settings,
    }
}

words! {
    /// Section kinds. A kind this build does not draw falls back to a plain row.
    pub enum SectionKind {
        Hero,
        Row,
        Ranked,
        Continue,
        Grid,
        Notice,
    }
}

impl NavItem {
    /// Whether this is one of the genre pages of `page`, which is Films or Series. The first word of
    /// a genre page's id says what it holds, and `kids.` holds both.
    #[must_use]
    #[inline]
    pub fn is_genre_of(&self, page: ScreenName) -> bool {
        let held = self
            .genre
            .as_deref()
            .and_then(|id| id.split_once('.'))
            .map(|(kind, _)| kind);
        self.screen == ScreenName::Genre
            && match page {
                ScreenName::Films => matches!(held, Some("film" | "kids-film" | "kids")),
                ScreenName::Series => matches!(held, Some("series" | "kids-series" | "kids")),
                _ => false,
            }
    }

    /// The entry whose name stands over the page of this screen: Films, Series, or one genre. The
    /// other pages have nothing over them.
    #[must_use]
    #[inline]
    pub fn over<'a>(nav: &'a [Self], screen: ScreenName, genre: Option<&str>) -> Option<&'a Self> {
        nav.iter().find(|item| {
            item.screen == screen
                && match screen {
                    ScreenName::Films | ScreenName::Series => true,
                    ScreenName::Genre => item.genre.as_deref() == genre,
                    _ => false,
                }
        })
    }
}

impl SectionKind {
    /// The kind to draw. Unknown kinds become a plain row.
    #[must_use]
    pub const fn drawn_as(self) -> Self {
        match self {
            Self::Unknown => Self::Row,
            known => known,
        }
    }
}

words! {
    /// What an image is for.
    pub enum ImageRole {
        Poster,
        Backdrop,
        Logo,
        Still,
        Avatar,
        /// A tall picture of the title with no words on it, to fill a portrait screen.
        Art,
    }
}

/// A day of the calendar, `YYYY-MM-DD`, as the place a title comes from writes it. The app writes
/// it out in the viewer's own words.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct CalendarDay(String);

/// A text that is not a calendar day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadCalendarDay;

impl fmt::Display for BadCalendarDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a calendar day is YYYY-MM-DD")
    }
}

impl core::error::Error for BadCalendarDay {}

impl CalendarDay {
    /// Read a day: four digits, a month from 01 to 12 and a day from 01 to 31.
    ///
    /// # Errors
    /// Text of another shape.
    pub fn parse(text: &str) -> Result<Self, BadCalendarDay> {
        let two = |a: u8, b: u8| {
            (a.is_ascii_digit() && b.is_ascii_digit()).then(|| (a - b'0') * 10 + (b - b'0'))
        };
        let fits = match text.as_bytes() {
            [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] => {
                [y1, y2, y3, y4].iter().all(|b| b.is_ascii_digit())
                    && two(*m1, *m2).is_some_and(|month| (1..=12).contains(&month))
                    && two(*d1, *d2).is_some_and(|day| (1..=31).contains(&day))
            }
            _ => false,
        };
        if fits {
            Ok(Self(String::from(text)))
        } else {
            Err(BadCalendarDay)
        }
    }

    /// The day as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for CalendarDay {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

#[cfg(feature = "schema")]
impl schemars::JsonSchema for CalendarDay {
    fn schema_name() -> alloc::borrow::Cow<'static, str> {
        "CalendarDay".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$",
            "description": "A day of the calendar, YYYY-MM-DD. The app writes it out in the viewer's own words."
        })
    }
}

words! {
    /// What the line under a title's logo on the profile chooser tells. The app writes the words.
    pub enum GateLineKind {
        /// The title comes out on `date`.
        Coming,
        /// A new season of the series starts on `date`.
        SeasonsComing,
        /// The title is number `rank` among today's most watched of its `media`.
        Ranked,
        /// No line.
        None,
    }
}

words! {
    /// The colour family of an age mark. The server picks it and each app paints it.
    pub enum AgeTone {
        Green,
        Yellow,
        Orange,
        Pink,
        Red,
        DarkRed,
        Blue,
        Grey,
    }
}

words! {
    /// Marks on a tile.
    pub enum BadgeKind {
        Ranked,
        New,
    }
}

words! {
    /// Events after which a screen should be read again.
    pub enum RefreshTrigger {
        Focus,
        SignIn,
        ProfileChange,
        ListChange,
        HistoryChange,
    }
}

wire! {
    /// One image address. Images go straight from the host to the viewer.
    pub struct Image {
        pub role: ImageRole,
        pub url: String,
        /// The picture's own width in pixels. One role may stand several times at different widths:
        /// a client takes the narrowest that fills its place, and the first when it cannot tell.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub width: Option<u32>,
    }

    /// Approved artwork and lettering for a wide card. Image roles are backdrop and logo.
    /// Coordinates are physical, measured from the left and top in whole thousandths of
    /// a 16:9 picture. The rectangle includes the logo file's transparent margins.
    pub struct CardArt {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub images: Vec<Image>,
        /// Templates use one `{width}` placeholder for the numeric width.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub picture: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub logo: Option<String>,
        /// Empty means the standard card backdrop widths, 500, 780 and 1280.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub picture_widths: Vec<u32>,
        /// Empty means the standard raster logo widths, 45, 92, 154, 185, 300 and 500.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub logo_widths: Vec<u32>,
        pub left: u32,
        pub top: u32,
        pub wide: u32,
        pub high: u32,
        /// When true, use the logo's alpha as a mask in the text colour.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub white: Option<bool>,
    }

    /// A mark on a tile.
    pub struct Badge {
        pub kind: BadgeKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub rank: Option<u32>,
    }

    /// One title in a section.
    pub struct Tile {
        pub title: TitleKey,
        pub name: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub images: Vec<Image>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub badges: Vec<Badge>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub tags: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
        /// Whole percent watched.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub percent: Option<u32>,
        /// The chosen artwork for wide cards, when the catalogue has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub card: Option<alloc::boxed::Box<CardArt>>,
    }

    /// One row, hero, grid or notice of a screen.
    pub struct Section {
        pub id: String,
        pub kind: SectionKind,
        /// Translated title.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub title: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub tiles: Vec<Tile>,
        /// Reads more of this section through `/v1/more/{cursor}`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub cursor: Option<Cursor>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub notice: Option<Notice>,
    }

    /// A built page.
    pub struct Screen {
        pub name: ScreenName,
        pub sections: Vec<Section>,
        /// Seconds this answer stays good.
        pub ttl_s: u32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub refresh_on: Vec<RefreshTrigger>,
        /// Reads more sections through `/v1/more/{cursor}`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub cursor: Option<Cursor>,
    }

    /// The next part of a screen or a section.
    pub struct More {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub sections: Vec<Section>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub tiles: Vec<Tile>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub cursor: Option<Cursor>,
    }

    /// One entry of the menu.
    pub struct NavItem {
        pub id: String,
        pub label: String,
        pub screen: ScreenName,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub genre: Option<String>,
    }

    /// The menu for this class and profile.
    pub struct Nav {
        pub items: Vec<NavItem>,
        pub ttl_s: u32,
    }

    /// One episode.
    pub struct Episode {
        pub number: u32,
        pub name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub overview: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub runtime_min: Option<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub images: Vec<Image>,
        /// Whole percent watched.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub percent: Option<u32>,
    }

    /// One season with its episodes.
    pub struct Season {
        pub number: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub name: Option<String>,
        pub episodes: Vec<Episode>,
    }

    /// A season named on a title page.
    pub struct SeasonSummary {
        pub number: u32,
        pub episode_count: u32,
    }

    /// An age mark, as this viewer reads it. Each screen picks its shape.
    pub struct AgeMark {
        pub label: String,
        pub tone: AgeTone,
    }

    /// Facts of one title.
    pub struct TitleDetail {
        pub title: TitleKey,
        pub name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub overview: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub year: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub runtime_min: Option<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub genres: Vec<String>,
        /// The best known of its cast, in billing order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub cast: Vec<String>,
        /// A film's directors, or the creators of a series.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub made_by: Vec<String>,
        /// Absent when the title has no rating in either system.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub age: Option<AgeMark>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub images: Vec<Image>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub seasons: Vec<SeasonSummary>,
        /// Hidden when empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub more_like_this: Vec<Tile>,
        /// True when this profile has saved the title.
        #[serde(default, skip_serializing_if = "core::ops::Not::not")]
        pub in_list: bool,
        /// What this profile said about the title.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub rating: Option<Rating>,
        /// Where this profile left off. Absent when there is nothing to go back to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub resume: Option<Resume>,
        /// When this title becomes available to watch. Absent when already available.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub available_from: Option<CalendarDay>,
        /// True when this profile set a reminder for when this title arrives.
        #[serde(default, skip_serializing_if = "core::ops::Not::not")]
        pub reminder_set: bool,
    }

    /// Where play picks up: the episode of a series, and 0 for one not started yet.
    pub struct Resume {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
        pub position_s: u32,
    }

    /// Search suggestions.
    pub struct Suggestions {
        pub items: Vec<String>,
    }

    /// Titles a visitor may look at before signing in, most watched first. A series also carries
    /// pictures of its first episodes, so a television can show the title as a slideshow.
    pub struct PublicTitles {
        pub titles: Vec<TitleDetail>,
    }

    /// The facts of the line under a title's logo on the profile chooser. Never words: the app
    /// writes them in the viewer's language, with the date in its own month names and digits.
    pub struct GateLine {
        pub kind: GateLineKind,
        /// The day, for `coming` and `seasons_coming`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub date: Option<CalendarDay>,
        /// The place from 1, for `ranked`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub rank: Option<u32>,
        /// Films or series, for `ranked`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub media: Option<TitleKind>,
    }

    /// One title shown over the profile chooser: its tile, with art, logo and poster, and its line.
    pub struct GateTitle {
        pub tile: Tile,
        pub line: GateLine,
    }

    /// Titles shown over the profile chooser before anyone has chosen a profile, at most three, in
    /// order. Chosen for the whole account: never above the most open tier among its profiles.
    pub struct ProfileGate {
        pub titles: Vec<GateTitle>,
        /// Seconds this answer stays good.
        pub ttl_s: u32,
    }
}

/// Opt-in for compact wide-card artwork on screen and pagination requests.
pub const CARD_ART_HEADER: &str = "client-card-art";
pub const CARD_ART_COMPACT: &str = "compact";
pub const CARD_PICTURE_WIDTHS: &[u32] = &[500, 780, 1280];
pub const CARD_LOGO_WIDTHS: &[u32] = &[45, 92, 154, 185, 300, 500];

impl CardArt {
    /// Select a compact asset for the drawn width. Callers may also read the older image list.
    #[must_use]
    pub fn compact_url(&self, role: ImageRole, pixels: u32) -> Option<String> {
        let (template, supplied, standard) = match role {
            ImageRole::Backdrop => (
                self.picture.as_deref()?,
                &self.picture_widths,
                CARD_PICTURE_WIDTHS,
            ),
            ImageRole::Logo => (self.logo.as_deref()?, &self.logo_widths, CARD_LOGO_WIDTHS),
            _ => return None,
        };
        let widths = if supplied.is_empty() {
            standard
        } else {
            supplied
        };
        let widths = widths.iter().copied().filter(|width| *width > 0);
        let width = widths
            .clone()
            .filter(|width| *width >= pixels)
            .min()
            .or_else(|| widths.max())?;
        Some(template.replacen("{width}", &width.to_string(), 1))
    }
}
