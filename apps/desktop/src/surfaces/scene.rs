//! What a screen leaves behind for a painter: a window's worth of parts, back to front.
//!
//! A part is a rectangle, a corner, a colour **by its role** and one mark - a plate, some words, a
//! picture or the caret. That vocabulary is the whole of what any painter has to implement, and it
//! is deliberately the part that needs no window system at all: integers and floats over measured
//! numbers, so the screens are built and checked on whatever machine builds the tree. The model is
//! `apps/xbox/surfaces/remote/paint.h`, which does the same thing for a surface whose toolkit is
//! not on this machine either.
//!
//! No colour, no corner and no font family is written here. A part names the **role**
//! (`Ink::Accent`, `Corner::Card`, `Letters::Body`) and the painter resolves it against
//! `brand.json`, so this surface has no second copy of the brand to drift from it. The tests in
//! `super` read `brand.json` and hold every role this file names to a key that file really has.

use contract::screen::{AgeMark, AgeTone};

use super::{Ask, LocalMove};

/// A rectangle in the window, in the window's own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub wide: f64,
    pub high: f64,
}

impl Rect {
    #[must_use]
    pub const fn new(x: f64, y: f64, wide: f64, high: f64) -> Self {
        Self { x, y, wide, high }
    }

    #[must_use]
    pub fn right(self) -> f64 {
        self.x + self.wide
    }

    #[must_use]
    pub fn bottom(self) -> f64 {
        self.y + self.high
    }

    /// Whether a pointer at this place is on this rectangle. The right and bottom edges belong to
    /// the next part, so two parts that share an edge never both answer.
    #[must_use]
    pub fn holds(self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// A colour, by the role `brand.json` gives it. Never a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Background,
    Surface,
    Raised,
    Text,
    Muted,
    Accent,
    AccentText,
    Join,
    JoinText,
    /// The middle grey of a quiet button over a picture, seen through. The web's `--over-picture`.
    Quiet,
    /// The two colours a viewer can ask for in a subtitle that are not the brand's.
    Yellow,
    Black,
}

impl Ink {
    /// The key under `colors` in `brand.json` that a painter resolves this against.
    #[must_use]
    pub const fn role(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Surface => "surface",
            Self::Raised => "raised",
            Self::Text => "text",
            Self::Muted => "muted",
            Self::Accent => "accent",
            Self::AccentText => "accent_text",
            Self::Join => "join",
            Self::JoinText => "join_text",
            Self::Quiet => "over_picture",
            Self::Yellow => "subtitle_yellow",
            Self::Black => "subtitle_black",
        }
    }
}

/// A corner, by the role `brand.json` gives it. Never a radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    Square,
    Button,
    Card,
    CompactCard,
    ChipEnd,
    Chip,
    Field,
    Panel,
    /// A small picture of a person: half as round as a field, so a square of 32 stays a square.
    Face,
    /// A panel's, on the upper two corners alone: the picture at the head of a card.
    PanelHead,
    /// A card's, on the side a line of writing ends alone: a poster its number stands against.
    CardEnd,
}

impl Corner {
    /// The key under `shape` in `brand.json`, or nothing for a square corner.
    #[must_use]
    pub const fn role(self) -> Option<&'static str> {
        match self {
            Self::Square => None,
            Self::Button => Some("button_radius"),
            Self::Card | Self::CardEnd => Some("card_radius"),
            Self::CompactCard => Some("card_radius_compact"),
            Self::ChipEnd => Some("chip_end_radius"),
            Self::Chip => Some("chip_radius"),
            Self::Field | Self::Face => Some("field_radius"),
            Self::Panel | Self::PanelHead => Some("panel_radius"),
        }
    }

    /// How much of its role's radius this corner takes.
    #[must_use]
    pub const fn share(self) -> f64 {
        match self {
            Self::Face => 0.5,
            _ => 1.0,
        }
    }
}

/// A typeface, by the role `brand.json` gives it. Never a family name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letters {
    Body,
    Display,
}

impl Letters {
    /// The key under `fonts` in `brand.json`. A language with its own face is the painter's to
    /// choose between `arabic`, `hebrew` and this one, from the language the words arrived in.
    #[must_use]
    pub const fn role(self) -> &'static str {
        match self {
            Self::Body => "body",
            Self::Display => "display",
        }
    }
}

/// Where words sit in the box they were given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// On the leading edge, which is the right in a language that runs that way.
    Start,
    /// In the middle of the box, both ways.
    Middle,
    /// On the trailing edge, so a column of facts ends in one line.
    End,
}

/// Direction of a linear gradient scrim drawn with a part's ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrimDir {
    TopToBottom,
    BottomToTop,
    LeftToRight,
    RightToLeft,
    /// Out from the middle of the top edge, as a light above the page falls: half the part's
    /// width across and all of its height down.
    Glow,
    /// Out from the middle of the part to its four edges.
    Middle,
}

/// Vector icon glyph drawn cleanly by the native painter and SVG exporter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Play,
    Pause,
    Info,
    Search,
    Bell,
    Download,
    Check,
    Settings,
    Help,
    Close,
    Back,
    ChevronRight,
    ChevronLeft,
    Lock,
    Trash,
    Plus,
    Back10,
    Forward10,
    Speed,
    Next,
    FullScreen,
    Speaker,
    Muted,
    LiveDot,
    Refresh,
    Subtitles,
    ChevronDown,
    /// The small solid arrow beside the viewer's picture.
    Caret,
    CaretUp,
    /// Out of the account.
    Leave,
    Edit,
    Globe,
    Person,
    Device,
    Phone,
    /// What was typed can be shown.
    Eye,
    /// What is shown can be hidden again.
    EyeOff,
    Alert,
    ThumbDown,
    ThumbUp,
    /// Two thumbs up.
    Love,
    Mail,
    /// A television or a monitor.
    Screen,
    /// A face, for the people of an account.
    Smile,
    /// Something that plays on its own.
    Preview,
    Star,
    History,
    /// Over to another account.
    Transfer,
    /// Something is wrong here.
    Flag,
}

/// The drawings the phone, the television and the Mac use, one file each.
macro_rules! drawn {
    ($name:literal) => {
        include_str!(concat!(
            "../../../apple/Sources/SurfacesShared/Resources/Icons.xcassets/",
            $name,
            ".imageset/",
            $name,
            ".svg"
        ))
    };
}

impl Glyph {
    /// The shared drawing of this mark, as an SVG file, or nothing for one a painter draws itself.
    #[must_use]
    pub const fn drawing(self) -> Option<&'static str> {
        Some(match self {
            Self::Play => drawn!("icon_play"),
            Self::Pause => drawn!("icon_pause"),
            Self::Info => drawn!("icon_info"),
            Self::Search => drawn!("icon_search"),
            Self::Bell => drawn!("icon_bell"),
            Self::Download => drawn!("icon_download"),
            Self::Check => drawn!("icon_check"),
            Self::Settings => drawn!("icon_gear"),
            Self::Help => drawn!("icon_question"),
            Self::Back => drawn!("icon_back"),
            Self::Plus => drawn!("icon_plus"),
            Self::Back10 => drawn!("icon_back_10"),
            Self::Forward10 => drawn!("icon_forward_10"),
            Self::Speed => drawn!("icon_speed"),
            Self::Next => drawn!("icon_next"),
            Self::FullScreen => drawn!("icon_full_screen"),
            Self::Speaker => drawn!("icon_speaker"),
            Self::Muted => drawn!("icon_muted"),
            Self::Subtitles => drawn!("icon_subtitles"),
            Self::Caret => drawn!("icon_caret_down"),
            // The same turned over, for what it opened.
            Self::CaretUp => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="m12 8 6 6H6z"/></svg>"#
            }
            Self::Leave => drawn!("icon_leave"),
            Self::Edit => drawn!("icon_pencil"),
            Self::Person => drawn!("icon_person"),
            Self::ThumbDown => drawn!("icon_thumb_down"),
            Self::ThumbUp => drawn!("icon_thumb_up"),
            Self::Love => drawn!("icon_love"),
            Self::Lock => drawn!("icon_locked"),
            Self::Smile => drawn!("icon_face"),
            // The web's own drawings (`icons.rs`), which the shared set does not have.
            Self::Device => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M4 6h18V4H4a2 2 0 0 0-2 2v11H0v3h14v-3H4V6Zm19 2h-6c-.55 0-1 .45-1 1v10c0 .55.45 1 1 1h6c.55 0 1-.45 1-1V9c0-.55-.45-1-1-1Zm-1 9h-4v-7h4v7Z"/></svg>"#
            }
            Self::Globe => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm6.93 6h-2.95a15.7 15.7 0 0 0-1.38-3.56A8.03 8.03 0 0 1 18.92 8ZM12 4.04c.83 1.2 1.48 2.53 1.91 3.96h-3.82c.43-1.43 1.08-2.76 1.91-3.96ZM4.26 14a8.2 8.2 0 0 1 0-4h3.38a16.5 16.5 0 0 0 0 4H4.26Zm.82 2h2.95c.32 1.25.78 2.45 1.38 3.56A8 8 0 0 1 5.08 16Zm2.95-8H5.08a8 8 0 0 1 4.33-3.56A15.7 15.7 0 0 0 8.03 8ZM12 19.96A14 14 0 0 1 10.09 16h3.82A14 14 0 0 1 12 19.96ZM14.34 14H9.66a14.7 14.7 0 0 1 0-4h4.68a14.6 14.6 0 0 1 0 4Zm.25 5.56c.6-1.11 1.06-2.31 1.38-3.56h2.95a8.03 8.03 0 0 1-4.33 3.56ZM16.36 14a16.5 16.5 0 0 0 0-4h3.38a8.2 8.2 0 0 1 0 4h-3.38Z"/></svg>"#
            }
            Self::Mail => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M20 4H4a2 2 0 0 0-2 2v12c0 1.1.9 2 2 2h16a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2Zm0 14H4V8l8 5 8-5v10Zm-8-7L4 6h16l-8 5Z"/></svg>"#
            }
            Self::Screen => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M21 3H3a2 2 0 0 0-2 2v12c0 1.1.9 2 2 2h5v2h8v-2h5a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2Zm0 14H3V5h18v12Z"/></svg>"#
            }
            Self::Preview => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M10 16.5l6-4.5-6-4.5v9ZM12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16Z"/></svg>"#
            }
            Self::Star => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M22 9.24l-7.19-.62L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21 12 17.27 18.18 21l-1.63-7.03L22 9.24ZM12 15.4l-3.76 2.27 1-4.28-3.32-2.88 4.38-.38L12 6.1l1.71 4.04 4.38.38-3.32 2.88 1 4.28L12 15.4Z"/></svg>"#
            }
            Self::History => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M13 3a9 9 0 0 0-9 9H1l3.89 3.89.07.14L9 12H6a7 7 0 1 1 2.05 4.95l-1.42 1.42A9 9 0 1 0 13 3Zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8H12Z"/></svg>"#
            }
            Self::Transfer => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M6.99 11 3 15l3.99 4v-3H14v-2H6.99v-3ZM21 9l-3.99-4v3H10v2h7.01v3L21 9Z"/></svg>"#
            }
            Self::Flag => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M5 21V4h9.2l.4 2H20v10h-6.2l-.4-2H7v7H5Zm2-9h8.05l.4 2H18V8h-5.05l-.4-2H7v6Z"/></svg>"#
            }
            Self::Eye => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M12 6a9.77 9.77 0 0 1 8.82 5.5 9.77 9.77 0 0 1-17.64 0A9.77 9.77 0 0 1 12 6Zm0-2C7 4 2.73 7.11 1 11.5 2.73 15.89 7 19 12 19s9.27-3.11 11-7.5C21.27 7.11 17 4 12 4Zm0 5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5Zm0-2a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9Z"/></svg>"#
            }
            Self::EyeOff => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M12 6a9.77 9.77 0 0 1 8.82 5.5 9.65 9.65 0 0 1-2.41 3.12l1.41 1.41A11.8 11.8 0 0 0 23 11.5C21.27 7.11 17 4 12 4c-1.27 0-2.49.2-3.64.57l1.65 1.65A9.6 9.6 0 0 1 12 6Zm-1.07 1.14L13 9.21c.57.25 1.03.71 1.28 1.28l2.07 2.07c.08-.34.14-.7.14-1.07A4.5 4.5 0 0 0 10.93 7.14ZM2.01 3.87l2.68 2.68A11.74 11.74 0 0 0 1 11.5C2.73 15.89 7 19 12 19c1.52 0 2.98-.29 4.32-.82l3.42 3.42 1.41-1.41L3.42 2.45 2.01 3.87Zm7.5 7.5 2.61 2.61a2.5 2.5 0 0 1-2.61-2.61Zm-3.4-3.4 1.75 1.75a4.5 4.5 0 0 0 5.91 5.91l.98.98c-.88.24-1.8.38-2.75.38a9.77 9.77 0 0 1-8.82-5.5 9.9 9.9 0 0 1 2.93-3.52Z"/></svg>"#
            }
            Self::Alert => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm1 15h-2v-2h2v2Zm0-4h-2V7h2v6Z"/></svg>"#
            }
            Self::Phone => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M8 2h8a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2Zm0 2v16h8V4H8Zm2.5 13h3v1.5h-3V17Z"/></svg>"#
            }
            Self::ChevronRight => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M10 6 8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6-6-6Z"/></svg>"#
            }
            // The web's own cross (`icons.rs`, `CROSS`): the shared set has none.
            // Its own way down (`DOWN`) too.
            Self::ChevronDown => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M12 16 5 9l1.4-1.4 5.6 5.6 5.6-5.6L19 9z"/></svg>"#
            }
            Self::Close => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M19 6.41 17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"/></svg>"#
            }
            _ => return None,
        })
    }
}

/// A title's age mark, drawn as a cinema ticket: one solid colour with a half round notch cut out
/// of each short side, so whatever is behind the ticket shows through.
///
/// It names its colour by the tone the server picked and never writes one down. The pairs are the
/// painter's, because they are a rating's own colours and not the brand's: a green ticket means the
/// same thing in every app this is built into.
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub label: String,
    pub tone: AgeTone,
    /// The label's type size. Every other measurement is a share of it.
    pub size: f64,
}

impl Ticket {
    /// Height, least width, the room on each side of the label and a notch's radius, in ems.
    pub const HIGH: f64 = 1.7;
    pub const LEAST_WIDE: f64 = 2.4;
    pub const BESIDE: f64 = 0.85;
    pub const NOTCH: f64 = 0.28;
    /// The ticket's own crisp corner, in pixels. Not a brand role.
    pub const CORNER: f64 = 2.0;
    /// The type size under which a notch is too small to read, and is left out.
    pub const NOTCH_FROM: f64 = 12.0;

    #[must_use]
    pub fn new(mark: &AgeMark, size: f64) -> Self {
        Self {
            label: mark.label.clone(),
            // The server knows which system the viewer reads, so a tone that arrives is painted as
            // it arrived. A label is ranked here only when this build cannot read the tone.
            tone: match mark.tone {
                AgeTone::Unknown => tone_of_label(&mark.label),
                known => known,
            },
            size,
        }
    }

    #[must_use]
    pub fn high(&self) -> f64 {
        self.size * Self::HIGH
    }

    #[must_use]
    pub fn notch(&self) -> f64 {
        if self.size < Self::NOTCH_FROM {
            0.0
        } else {
            self.size * Self::NOTCH
        }
    }

    /// About how wide the ticket is. A painter with a font measures the label instead; this is for
    /// the box a ticket is centred in and for the exporter that has no font.
    #[must_use]
    pub fn about_wide(&self) -> f64 {
        let label: f64 = self
            .label
            .chars()
            .map(|c| match c {
                ' ' | '-' | '1' => 0.46,
                'M' | 'W' => 0.92,
                _ => 0.68,
            })
            .sum();
        self.size * (label + 2.0 * Self::BESIDE).max(Self::LEAST_WIDE)
    }
}

/// The tone of a published label that came without a readable one. Anything nobody published is
/// grey, which is what "not rated" wears: a label is never turned into the nearest certificate.
fn tone_of_label(label: &str) -> AgeTone {
    match label.trim().to_ascii_uppercase().as_str() {
        "U" | "G" | "TV-Y" | "TV-G" | "ALL" => AgeTone::Green,
        "PG" | "TV-PG" | "TV-Y7" | "TV-Y7-FV" | "8+" => AgeTone::Yellow,
        "12" | "12A" | "PG-13" | "TV-14" | "12+" => AgeTone::Orange,
        "15" | "15+" => AgeTone::Pink,
        "18" | "R" | "TV-MA" | "16+" | "18+" => AgeTone::Red,
        "NC-17" => AgeTone::DarkRed,
        "R18" => AgeTone::Blue,
        _ => AgeTone::Grey,
    }
}

/// Some of the words of a part, counted as a painter counts them: in UTF-16 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stretch {
    pub from: usize,
    pub long: usize,
    /// It leads somewhere, so it is underlined.
    pub link: bool,
    /// Regular weight in text ink (rather than bold 600), e.g., credit names after a muted label.
    pub plain: bool,
}

/// The one thing a part draws.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A filled rectangle with this part's corner.
    Plate,
    /// Frosted glass: whatever is drawn before it, blurred and darkened, in this part's corner.
    Glass,
    /// A linear gradient of this part's ink clipped to this part's corner.
    Scrim {
        dir: ScrimDir,
        from_alpha: f64,
        to_alpha: f64,
    },
    /// A crisp vector icon drawn in this part's ink.
    Glyph { kind: Glyph },
    /// Words, at a measured size and weight, in this part's ink.
    Words {
        text: String,
        size: f64,
        weight: u16,
        letters: Letters,
        align: Align,
        /// Baseline to baseline where the words wrap, or the typeface's own when it is nothing.
        leading: Option<f64>,
        /// A calendar day, `2026-12-27`, that these words name. A painter that knows how the
        /// viewer's language writes a day writes it that way, and one that does not draws the words.
        day: Option<String>,
        /// A ticket straight after the words. The painter places it, because only the painter has
        /// a font and knows where the words end. The words are cut short before the ticket is.
        ticket: Option<Ticket>,
        /// The stretch of the words that stands out: heavier, and in the text ink.
        loud: Option<String>,
        /// Stretches that are heavier, or lead somewhere and are underlined.
        marked: Vec<Stretch>,
        /// Room between the letters, in ems. Below nothing draws them together.
        spaced: f64,
    },
    /// A numeral that starts at its box's start and is written on its foot: a line of this part's ink
    /// round the page's own ground.
    /// It fades out between two places, from its box's start.
    Numeral {
        text: String,
        size: f64,
        line: f64,
        fade: (f64, f64),
    },
    /// An age mark on its own, in the middle of its box.
    Ticket(Ticket),
    /// A picture from this address, filling the part and clipped to its corner. The plate under it
    /// is a part of its own, so a picture that has not arrived leaves the plate showing.
    Picture { url: String },
    /// One artwork/lettering pair. Both layers use the same picture coordinate system.
    CardArt {
        picture: String,
        logo: String,
        fallback: Option<(String, String)>,
        at: [u32; 4],
        white: bool,
    },
    /// The light the picture at this address throws on the page, strongest at the top of the part and
    /// gone at its foot. A painter reads the colour off the picture, and draws nothing until it can.
    Glow { url: String },
    /// A square of cells for a camera to read, each dark one in this part's ink, row by row.
    Code { across: usize, dark: Vec<bool> },
    /// Where typing goes: straight after these words, at this size, which a painter measures.
    Caret { after: String, size: f64 },
    /// A title's own lettering from this address, whole, at the leading foot of the part and never
    /// larger than it is. Until it comes nothing is drawn; if it cannot, the title's name is.
    Lettering {
        url: String,
        name: String,
        /// The type of that name: its size, its weight and its line.
        else_as: (f64, u16, f64),
    },
    /// The brand's lockup, at the size of this part. Which file that is comes from `brand.json`'s
    /// own `assets`, so the mark names no file and no brand.
    Lockup,
}

/// What a press on a part asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    /// Put the caret in this field.
    Field(Field),
    /// Do this.
    Does(Ask),
    /// Seek the player along this left-to-right timeline bar.
    Scrub,
}

/// A field a viewer types into. The surface holds what is typed; the scene draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Name,
    Email,
    Password,
    NewPassword,
    Code,
    Pin,
    Search,
    HelpSearch,
    StepUpPassword,
    StepUpCode,
    ProfileName,
    TransferEmail,
}

impl Field {
    /// Whether what is typed is drawn as itself. A password is not, so the characters a viewer
    /// typed never reach the scene at all, let alone a painter or a screen capture.
    #[must_use]
    pub const fn secret(self) -> bool {
        matches!(
            self,
            Self::Password | Self::NewPassword | Self::Pin | Self::StepUpPassword
        )
    }
}

/// One part of a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub rect: Rect,
    pub ink: Ink,
    pub corner: Corner,
    pub mark: Mark,
    pub touch: Option<Touch>,
    /// What a reader is told this part is, already in the viewer's own language. Empty where the
    /// mark says it: words say themselves.
    pub says: String,
    /// True when keyboard focus currently sits on this interactive part.
    pub focused: bool,
    /// Opacity multiplier in `0.0..=1.0` applied by the painter to this part's ink.
    pub alpha: f64,
    /// Optional stroke outline `(ink, alpha, width_px)` drawn around the part's rounded rect.
    pub border: Option<(Ink, f64, f64)>,
    /// How far this part leans, in degrees clockwise about its own middle.
    pub turn: f64,
    /// Which height of a picture stays in view where its part is flatter than it: 0 its top, 1 its
    /// foot, and a half where nothing says.
    pub keeps: f64,
    /// True to fit a picture whole inside its box (`contain`) instead of cropping (`cover`), used
    /// when a title only has a tall poster inside a wide tile or hero.
    pub fit: bool,
    /// True for a scrim that ramps linearly rather than easing at both ends (matching Web/Mac
    /// CSS/SwiftUI linear and elliptical door shades).
    pub straight: bool,
    /// True for a part that runs past the window's side on purpose: the tile after the last of a row.
    pub past: bool,
    /// True for a control with only a mark, whose words come up over it under the pointer.
    pub tip: bool,
    /// Optional already-decoded fallback picture URL (e.g. a card's smaller image) to display
    /// without blinking while a wider picture URL loads for a grown hover card.
    pub fallback: Option<String>,
    /// True to keep this part's horizontal position unflipped in right-to-left languages.
    pub keep_x: bool,
    /// True to draw this part's glyphs, corners and text left to right in every language.
    pub ltr: bool,
    /// Visible (or masked for secrets) text currently inside a `Touch::Field` control, exposed to
    /// screen readers via `accessibilityValue`.
    pub field_value: Option<String>,
}

impl Part {
    #[must_use]
    pub fn plate(rect: Rect, ink: Ink, corner: Corner) -> Self {
        Self {
            rect,
            ink,
            corner,
            mark: Mark::Plate,
            touch: None,
            says: String::new(),
            focused: false,
            alpha: 1.0,
            border: None,
            turn: 0.0,
            keeps: 0.5,
            fit: false,
            straight: false,
            tip: false,
            past: false,
            fallback: None,
            keep_x: false,
            ltr: false,
            field_value: None,
        }
    }

    #[must_use]
    pub fn with_fallback(mut self, url: String) -> Self {
        self.fallback = Some(url);
        self
    }

    /// Frosted glass over whatever is already in the scene.
    #[must_use]
    pub fn glass(rect: Rect, corner: Corner) -> Self {
        Self {
            mark: Mark::Glass,
            border: Some((Ink::Text, 0.15, 0.5)),
            ..Self::plate(rect, Ink::Background, corner)
        }
    }

    #[must_use]
    pub fn scrim(
        rect: Rect,
        ink: Ink,
        corner: Corner,
        dir: ScrimDir,
        from_alpha: f64,
        to_alpha: f64,
    ) -> Self {
        Self {
            rect,
            ink,
            corner,
            mark: Mark::Scrim {
                dir,
                from_alpha: from_alpha.clamp(0.0, 1.0),
                to_alpha: to_alpha.clamp(0.0, 1.0),
            },
            touch: None,
            says: String::new(),
            focused: false,
            alpha: 1.0,
            border: None,
            turn: 0.0,
            keeps: 0.5,
            fit: false,
            straight: false,
            tip: false,
            past: false,
            fallback: None,
            keep_x: false,
            ltr: false,
            field_value: None,
        }
    }

    /// The light of this picture, over the top of a page.
    #[must_use]
    pub fn glow(rect: Rect, url: impl Into<String>) -> Self {
        let mut part = Self::plate(rect, Ink::Background, Corner::Square);
        part.mark = Mark::Glow { url: url.into() };
        part
    }

    #[must_use]
    pub fn glyph(rect: Rect, ink: Ink, kind: Glyph) -> Self {
        Self {
            rect,
            ink,
            corner: Corner::Square,
            mark: Mark::Glyph { kind },
            touch: None,
            says: String::new(),
            focused: false,
            alpha: 1.0,
            border: None,
            turn: 0.0,
            keeps: 0.5,
            fit: false,
            straight: false,
            tip: false,
            past: false,
            fallback: None,
            keep_x: false,
            ltr: false,
            field_value: None,
        }
    }

    #[must_use]
    pub fn words(rect: Rect, ink: Ink, text: impl Into<String>, size: f64, weight: u16) -> Self {
        Self {
            rect,
            ink,
            corner: Corner::Square,
            mark: Mark::Words {
                text: text.into(),
                size,
                weight,
                letters: Letters::Body,
                align: Align::Start,
                leading: None,
                day: None,
                ticket: None,
                loud: None,
                marked: Vec::new(),
                spaced: 0.0,
            },
            touch: None,
            says: String::new(),
            focused: false,
            alpha: 1.0,
            border: None,
            turn: 0.0,
            keeps: 0.5,
            fit: false,
            straight: false,
            tip: false,
            past: false,
            fallback: None,
            keep_x: false,
            ltr: false,
            field_value: None,
        }
    }

    /// The same words, in the middle of their box: what a button's label does.
    #[must_use]
    pub fn middle(mut self) -> Self {
        if let Mark::Words { align, .. } = &mut self.mark {
            *align = Align::Middle;
        }
        self
    }

    /// The same words, against the trailing edge of their box.
    #[must_use]
    pub fn ending(mut self) -> Self {
        if let Mark::Words { align, .. } = &mut self.mark {
            *align = Align::End;
        }
        self
    }

    /// The same words, which name this day of the calendar.
    #[must_use]
    pub fn on_day(mut self, date: &str) -> Self {
        if let Mark::Words { day, .. } = &mut self.mark {
            *day = Some(date.to_owned());
        }
        self
    }

    /// An age mark in the middle of this box.
    #[must_use]
    pub fn ticket(rect: Rect, ticket: Ticket) -> Self {
        let mut part = Self::plate(rect, Ink::Text, Corner::Square);
        part.mark = Mark::Ticket(ticket);
        part
    }

    /// The same words, with this much from one baseline to the next where they wrap.
    #[must_use]
    pub fn leading(mut self, high: f64) -> Self {
        if let Mark::Words { leading, .. } = &mut self.mark {
            *leading = Some(high);
        }
        self
    }

    /// The same words, with an age mark straight after them.
    #[must_use]
    pub fn then_ticket(mut self, given: Option<Ticket>) -> Self {
        if let Mark::Words { ticket, .. } = &mut self.mark {
            *ticket = given;
        }
        self
    }

    /// The same words, with this stretch of them standing out.
    #[must_use]
    pub fn loud(mut self, stretch: impl Into<String>) -> Self {
        if let Mark::Words { loud, .. } = &mut self.mark {
            *loud = Some(stretch.into());
        }
        self
    }

    /// The same words, with this much room between the letters, in ems.
    #[must_use]
    pub fn spaced(mut self, ems: f64) -> Self {
        if let Mark::Words { spaced, .. } = &mut self.mark {
            *spaced = ems;
        }
        self
    }

    /// The same words, with these stretches of them heavier or underlined.
    #[must_use]
    pub fn marked(mut self, stretches: Vec<Stretch>) -> Self {
        if let Mark::Words { marked, .. } = &mut self.mark {
            *marked = stretches;
        }
        self
    }

    /// A place in a list, as a numeral in outline.
    #[must_use]
    pub fn numeral(
        rect: Rect,
        text: impl Into<String>,
        size: f64,
        line: f64,
        fade: (f64, f64),
    ) -> Self {
        let mut part = Self::plate(rect, Ink::Text, Corner::Square);
        part.mark = Mark::Numeral {
            text: text.into(),
            size,
            line,
            fade,
        };
        part
    }

    /// A square for a camera to read.
    #[must_use]
    pub fn code(rect: Rect, ink: Ink, across: usize, dark: Vec<bool>) -> Self {
        let mut part = Self::plate(rect, ink, Corner::Square);
        part.mark = Mark::Code { across, dark };
        part
    }

    /// The age mark this part draws, alone or after its words.
    #[must_use]
    pub fn age(&self) -> Option<&Ticket> {
        match &self.mark {
            Mark::Ticket(ticket) => Some(ticket),
            Mark::Words { ticket, .. } => ticket.as_ref(),
            _ => None,
        }
    }

    #[must_use]
    pub fn picture(rect: Rect, corner: Corner, url: impl Into<String>) -> Self {
        Self {
            rect,
            ink: Ink::Raised,
            corner,
            mark: Mark::Picture { url: url.into() },
            touch: None,
            says: String::new(),
            focused: false,
            alpha: 1.0,
            border: None,
            turn: 0.0,
            keeps: 0.5,
            fit: false,
            straight: false,
            tip: false,
            past: false,
            fallback: None,
            keep_x: false,
            ltr: false,
            field_value: None,
        }
    }

    /// A title's own lettering.
    #[must_use]
    pub fn lettering(rect: Rect, url: impl Into<String>, name: impl Into<String>) -> Self {
        let mut part = Self::plate(rect, Ink::Text, Corner::Square);
        part.mark = Mark::Lettering {
            url: url.into(),
            name: name.into(),
            else_as: (56.0, 800, 66.0),
        };
        part
    }

    /// The type a title's name is in where its lettering cannot be had.
    #[must_use]
    pub fn named_as(mut self, size: f64, weight: u16, line: f64) -> Self {
        if let Mark::Lettering { else_as, .. } = &mut self.mark {
            *else_as = (size, weight, line);
        }
        self
    }

    /// Keep this height of the picture in view.
    #[must_use]
    pub fn keeping(mut self, height: f64) -> Self {
        self.keeps = height;
        self
    }

    /// Show the picture whole inside its box (`contain`) when `fit` is true, else fill (`cover`).
    #[must_use]
    pub fn fitted(mut self, fit: bool) -> Self {
        self.fit = fit;
        self
    }

    /// Draw a scrim with a straight linear ramp rather than eased ends.
    #[must_use]
    pub fn straight(mut self) -> Self {
        self.straight = true;
        self
    }

    /// This part may run past the window's side.
    #[must_use]
    pub fn running_past(mut self) -> Self {
        self.past = true;
        self
    }

    #[must_use]
    pub fn opacity(mut self, alpha: f64) -> Self {
        self.alpha = alpha.clamp(0.0, 1.0);
        self
    }

    #[must_use]
    pub fn border(mut self, ink: Ink, alpha: f64, width: f64) -> Self {
        self.border = Some((ink, alpha.clamp(0.0, 1.0), width.max(0.5)));
        self
    }

    #[must_use]
    pub fn leaning(mut self, degrees: f64) -> Self {
        self.turn = degrees;
        self
    }

    #[must_use]
    pub fn touched(mut self, touch: Touch) -> Self {
        self.touch = Some(touch);
        self
    }

    #[must_use]
    pub fn saying(mut self, says: impl Into<String>) -> Self {
        self.says = says.into();
        self
    }

    #[must_use]
    pub fn displayed(mut self) -> Self {
        if let Mark::Words { letters, .. } = &mut self.mark {
            *letters = Letters::Display;
        }
        self
    }

    /// Keep this part's horizontal position in place in right-to-left languages.
    #[must_use]
    pub fn keep_x(mut self) -> Self {
        self.keep_x = true;
        self
    }

    /// Keep both position and internal layout left to right in every language (film time).
    #[must_use]
    pub fn left_to_right(mut self) -> Self {
        self.keep_x = true;
        self.ltr = true;
        self
    }

    /// Whether a viewer can be taken here by the keyboard or by a reader. A part that only stops a
    /// press from reaching what is behind it answers the pointer and is no place to be.
    #[must_use]
    pub fn reachable(&self) -> bool {
        match &self.touch {
            Some(Touch::Does(Ask::Local(LocalMove::Noop))) => !self.says.is_empty(),
            touch => touch.is_some(),
        }
    }

    /// The words this part draws, or nothing where it draws none.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match &self.mark {
            Mark::Words { text, .. } => Some(text),
            _ => None,
        }
    }
}

/// A title's tile on the page: the part that is pressed, and the whole of the tile's own box.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub part: usize,
    pub rect: Rect,
    pub tile: contract::screen::Tile,
    pub kind: contract::screen::SectionKind,
}

/// A run of parts that comes up over the page and goes again. The painter moves it, and what it is on
/// top of stays as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Over {
    /// The same one while this is the same.
    pub key: String,
    pub first: usize,
    pub count: usize,
    /// The point it grows about, and the share of its size it starts at.
    pub about: (f64, f64),
    pub from: f64,
    /// Milliseconds in and out: of the growing, and of the fading.
    pub moves: (u32, u32),
    pub fades: (u32, u32),
    /// How the two fades run and how the growing does, as a style sheet's `cubic-bezier`.
    pub curves: ([f64; 4], [f64; 4]),
    pub moving: [f64; 4],
    /// The first of its parts throws a shadow.
    pub shadow: bool,
}

/// A window's worth of parts, back to front, and what the viewer is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub face: super::Face,
    pub window: super::sizes::Window,
    pub rtl: bool,
    /// Where the pointer stands in a saved picture, which has none of its own.
    pub pointer: Option<(f64, f64)>,
    /// How many pixels a saved picture has to one of the window.
    pub pixels: f64,
    /// How far into coming up a saved picture shows what is over the page, in milliseconds.
    pub moment: Option<f64>,
    /// The language the words are in, for a painter that writes a day.
    pub lang: String,
    /// A page that fades in when it is opened, by its address. The painter fades once per address.
    pub arrives: Option<String>,
    pub parts: Vec<Part>,
    pub spots: Vec<Spot>,
    pub overs: Vec<Over>,
    /// The disc that asks what a viewer thinks, where it stands.
    pub thumb: Option<Rect>,
    /// First part index belonging to an active modal trap (`0` when no modal is open), so screen
    /// readers do not expose static background text behind a modal or popover.
    pub modal_from: usize,
}

impl Scene {
    #[must_use]
    pub fn new(face: super::Face, window: super::sizes::Window) -> Self {
        Self {
            face,
            window,
            rtl: false,
            pointer: None,
            pixels: 1.0,
            moment: None,
            lang: String::from("en"),
            arrives: None,
            parts: Vec::new(),
            spots: Vec::new(),
            overs: Vec::new(),
            thumb: None,
            modal_from: 0,
        }
    }

    pub fn add(&mut self, part: Part) {
        self.parts.push(part);
    }

    /// Clear interactivity on all previously added background parts so a modal traps pointer
    /// clicks, `Tab` focus cycling, and screen-reader traversal strictly inside itself.
    pub fn trap_modal(&mut self) {
        for part in &mut self.parts {
            part.touch = None;
            part.focused = false;
        }
        self.modal_from = self.parts.len();
    }

    /// Whether a painter draws the focus ring round this part. A field in use already wears a
    /// solid line, on itself or on the box of it that is being typed in, and gets no second one.
    #[must_use]
    pub fn ringed(&self, part: &Part) -> bool {
        let lined = |other: &Part| {
            other.border.is_some_and(|(_, alpha, _)| alpha >= 1.0)
                && part.rect.holds(other.rect.x, other.rect.y)
        };
        part.focused
            && !(matches!(part.touch, Some(Touch::Field(_))) && self.parts.iter().any(lined))
    }

    /// Every word this scene draws, in the order it draws them.
    #[must_use]
    pub fn words(&self) -> Vec<&str> {
        self.parts.iter().filter_map(Part::text).collect()
    }

    /// Whether this scene draws these words anywhere.
    #[must_use]
    pub fn says(&self, text: &str) -> bool {
        self.parts.iter().any(|part| {
            part.text() == Some(text)
                || part.says == text
                || part.age().is_some_and(|ticket| ticket.label == text)
        })
    }

    /// The front-most part at this place that answers the pointer.
    #[must_use]
    pub fn at(&self, x: f64, y: f64) -> Option<usize> {
        self.parts
            .iter()
            .rposition(|part| part.touch.is_some() && part.rect.holds(x, y))
    }

    /// What a press at this place asks for: the front-most part that answers, because the parts
    /// are held back to front and a painter draws them in that order.
    #[must_use]
    pub fn touch(&self, x: f64, y: f64) -> Option<&Touch> {
        self.parts[self.at(x, y)?].touch.as_ref()
    }

    /// Every part that is at least partly outside the window. A screen that lays a part outside it
    /// has drawn it nowhere, which is what the tests of each screen use this to refuse. A picture
    /// of the leaning wall and a light are hung past the edges on purpose.
    #[must_use]
    pub fn outside(&self) -> Vec<&Part> {
        self.parts
            .iter()
            .filter(|part| {
                !part.past
                    && part.turn == 0.0
                    && !matches!(part.mark, Mark::Scrim { .. } | Mark::Glow { .. })
            })
            .filter(|part| {
                part.rect.x < 0.0
                    || part.rect.y < 0.0
                    || part.rect.right() > self.window.wide + 0.01
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Corner, Field, Ink, Letters, Part, Rect, Ticket, tone_of_label};
    use crate::surfaces::reading::brand;
    use contract::screen::{AgeMark, AgeTone};

    /// Every role this file names is a key `brand.json` really has. This is what makes the surface
    /// brand free rather than brand ignorant: a role that no longer resolves fails here instead of
    /// turning a corner square or a colour black on a viewer's screen, which is what
    /// `apps/web/style.css`'s chip did this week by reading a role that was not its own.
    #[test]
    fn every_role_a_part_can_name_is_a_key_the_brand_file_has() {
        let brand = brand();
        let colors = brand["colors"].as_object().expect("brand colors");
        for ink in [
            Ink::Background,
            Ink::Surface,
            Ink::Raised,
            Ink::Text,
            Ink::Muted,
            Ink::Accent,
            Ink::AccentText,
            Ink::Join,
            Ink::JoinText,
        ] {
            assert!(
                colors.contains_key(ink.role()),
                "brand.json has no colour {}",
                ink.role()
            );
        }
        let shape = brand["shape"].as_object().expect("brand shape");
        for corner in [
            Corner::Button,
            Corner::Card,
            Corner::Chip,
            Corner::Field,
            Corner::Panel,
        ] {
            let role = corner.role().expect("a corner with a role");
            assert!(shape.contains_key(role), "brand.json has no corner {role}");
        }
        assert_eq!(Corner::Square.role(), None);
        let fonts = brand["fonts"].as_object().expect("brand fonts");
        for letters in [Letters::Body, Letters::Display] {
            assert!(
                fonts.contains_key(letters.role()),
                "brand.json has no face {}",
                letters.role()
            );
        }
    }

    /// No part of this surface writes a colour, a radius or a family name down. The check is on
    /// this crate's own surfaces, read as text: a hex colour or a `#` anywhere in them is a value
    /// with a second home, and the brand file stops deciding it.
    #[test]
    fn no_screen_writes_a_colour_of_its_own() {
        for file in [
            "scene.rs",
            "mod.rs",
            "sizes.rs",
            "cards.rs",
            "door.rs",
            "gate.rs",
            "browse.rs",
            "letters.rs",
            "watch.rs",
            "downloads.rs",
            "notifications.rs",
            "help.rs",
            "settings.rs",
        ] {
            let whole =
                crate::surfaces::reading::source(&format!("apps/desktop/src/surfaces/{file}"));
            // The screens, not the tests of them: a test has to be able to write down the thing
            // it refuses, which is what this very test does three lines below.
            let text = whole.split("#[cfg(test)]").next().unwrap_or("").to_owned();
            for (number, line) in text.lines().enumerate() {
                // A doc comment may quote the reference, which names `rgb(20, 20, 20)` and
                // `rgba(128,128,128,0.4)`: prose about what Netflix drew is not this surface
                // drawing one. Code may not.
                let code = line.split("//").next().unwrap_or("");
                assert!(
                    !code.split("#").skip(1).any(|tail| matches!(
                        tail.chars().take_while(char::is_ascii_hexdigit).count(),
                        3 | 4 | 6 | 8
                    )) && !code.contains("rgb(")
                        && !code.contains("rgba(")
                        && !code.contains("Inter"),
                    "{file}:{} writes a look value: {line}",
                    number + 1
                );
            }
        }
    }

    #[test]
    fn a_rectangle_owns_its_top_left_corner_and_not_its_bottom_right() {
        let rect = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert!(rect.holds(10.0, 20.0));
        assert!(rect.holds(109.9, 69.9));
        // The far edges belong to whatever is next, so two parts sharing an edge never both
        // answer a press.
        assert!(!rect.holds(110.0, 40.0));
        assert!(!rect.holds(40.0, 70.0));
        assert!(!rect.holds(9.9, 40.0));
        assert_eq!((rect.right(), rect.bottom()), (110.0, 70.0));
    }

    #[test]
    fn a_password_field_is_the_one_that_never_draws_what_was_typed() {
        assert!(Field::Password.secret());
        assert!(Field::NewPassword.secret());
        assert!(Field::Pin.secret());
        assert!(Field::StepUpPassword.secret());
        assert!(!Field::Name.secret());
        assert!(!Field::Email.secret());
        assert!(!Field::Code.secret());
        assert!(!Field::Search.secret());
        assert!(!Field::HelpSearch.secret());
        assert!(!Field::StepUpCode.secret());
    }

    #[test]
    fn a_part_says_what_it_draws() {
        let part = Part::words(
            Rect::new(0.0, 0.0, 10.0, 10.0),
            Ink::Text,
            "hello",
            16.0,
            400,
        );
        assert_eq!(part.text(), Some("hello"));
        assert_eq!(
            Part::plate(Rect::new(0.0, 0.0, 1.0, 1.0), Ink::Raised, Corner::Card).text(),
            None
        );
    }

    #[test]
    fn a_ticket_wears_the_server_s_tone_and_ranks_a_label_only_without_one() {
        let ticket = |label: &str, tone| {
            Ticket::new(
                &AgeMark {
                    label: label.to_owned(),
                    tone,
                },
                14.0,
            )
        };
        // Israel's 16+ is the fourth band there, and the server says so.
        assert_eq!(ticket("16+", AgeTone::Pink).tone, AgeTone::Pink);
        assert_eq!(ticket("18", AgeTone::Grey).tone, AgeTone::Grey);
        assert_eq!(ticket("16+", AgeTone::Unknown).tone, AgeTone::Red);
        assert_eq!(ticket("FSK 16", AgeTone::Unknown).tone, AgeTone::Grey);
        for (tone, labels) in [
            (AgeTone::Green, &["U", "G", "TV-Y", "TV-G", "All"][..]),
            (AgeTone::Yellow, &["PG", "TV-PG", "TV-Y7", "8+"]),
            (AgeTone::Orange, &["12", "12A", "PG-13", "TV-14", "12+"]),
            (AgeTone::Pink, &["15", "15+"]),
            (AgeTone::Red, &["18", "R", " tv-ma ", "18+"]),
            (AgeTone::DarkRed, &["NC-17"]),
            (AgeTone::Blue, &["R18"]),
            (AgeTone::Grey, &["NR", "", "PG13", "17"]),
        ] {
            for label in labels {
                assert_eq!(tone_of_label(label), tone, "{label:?}");
            }
        }
    }

    #[test]
    fn a_ticket_keeps_the_shape_the_other_apps_draw() {
        let of = |label: &str, size| Ticket {
            label: label.to_owned(),
            tone: AgeTone::Red,
            size,
        };
        let ticket = of("16+", 20.0);
        assert!((ticket.high() - 34.0).abs() < 0.001);
        assert!((ticket.notch() - 5.6).abs() < 0.001);
        assert!(
            (of("U", 20.0).about_wide() - 48.0).abs() < 0.001,
            "2.4em at least"
        );
        assert!(of("TV-MA", 20.0).about_wide() > ticket.about_wide());
        // Too small to read under 12 px, so there is none.
        assert!(of("16+", 11.9).notch() == 0.0);
    }
}
