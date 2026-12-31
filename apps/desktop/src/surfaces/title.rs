//! A title's pop-up window over the page it was opened from: 930 wide (never wider than the page
//! less 48 each side), 32 under the top, surface ground over 70% black, 16:9 picture fading into
//! the surface, 48 inside edge, sticky 36 round cross, More Like This three across.
//!
//! The web's pop-up (`apps/web/style.css`, `@media (min-width: 960px)`) and the Mac's
//! (`MacTitle.swift`), number for number. Laid out whole and scrolled inside the window while the
//! page behind stays drawn and still.

use contract::command::Command;
use contract::core_msg::Action;
use contract::screen::{Image, ImageRole, Season, Tile, TitleDetail};
use contract::{EpisodeRef, TitleKey, TitleKind};

use super::browse::length;
use super::letters::{lines_of, wide_of};
use super::peek::{self, GREY};
use super::scene::{Corner, Glyph, Ink, Over, Part, Rect, Scene, ScrimDir, Stretch, Ticket, Touch};
use super::{Ask, LocalMove, Surface, report};

/// Maximum pop-up width and minimum margin on each side of the window.
const PANEL_WIDE: f64 = 930.0;
const OUTER_SIDE: f64 = 48.0;
/// Room above the pop-up at rest and below it when scrolled to the foot.
const PANEL_TOP: f64 = 32.0;
const PANEL_BOTTOM: f64 = 32.0;
/// Inside horizontal padding and bottom foot padding of the pop-up body.
const INSIDE: f64 = 48.0;
const FOOT: f64 = 48.0;
/// Round close cross: 36 diameter, 16 from the top and trailing edge, 18 glyph.
const CLOSE_SIZE: f64 = 36.0;
const CLOSE_INSET: f64 = 16.0;
const CLOSE_GLYPH: f64 = 18.0;
/// Backdrop scrim opacity over the page behind.
const SCRIM_ALPHA: f64 = 0.70;
/// How much of the 16:9 picture the bottom fade into `surface` reaches over.
const SHADE_UNDER: f64 = 0.56;
/// Under the controls, which stand on the picture, and from the picture's foot to the facts.
const UNDER_CONTROLS: f64 = 28.0;
const TO_FACTS: f64 = 12.0;
/// The play button, each disc beside it, and what is between them.
const PLAY: f64 = 44.0;
const PLAY_TEXT: f64 = 16.0;
const DISC: f64 = 40.0;
const BESIDE_PLAY: f64 = 12.0;
const BETWEEN: f64 = 8.0;
/// From the picture's foot to the flag across from them (centred with the Play button).
const FLAG_FOOT: f64 = 30.0;
/// The title's own lettering, or its name: the type, and its line.
const LETTERING: (f64, f64) = (380.0, 120.0);
const NAME: (f64, f64) = (44.0, 52.0);
const NAME_WIDE: f64 = 620.0;
const OVER_CONTROLS: f64 = 20.0;
/// From one section to the next, and a heading: its type and its box.
const SECTION: f64 = 36.0;
const HEADING: (f64, f64) = (24.0, 29.5);
/// A line of body text: its type and its box.
const BODY: (f64, f64) = (16.0, 26.0);
/// The facts: the share the story takes, and what is between it and the kinds.
const STORY: (f64, f64) = (0.62, 32.0);
/// An episode: the room its number takes, its picture, the air over and under it, and its words.
const NUMBER: f64 = 48.0;
const STILL: (f64, f64) = (136.0, 76.5);
const EPISODE_AIR: f64 = 16.0;
const WORDS: (f64, f64) = (16.0, 560.0);
/// The titles like this one: how many across, and what is between them.
const LIKE: (f64, f64) = (3.0, 16.0);

/// Pop-up motion matching `title-popup.md` and `apps/web/style.css`.
const OPEN_SCALE_MS: u32 = 300;
const CLOSE_MS: u32 = 250;
const OPEN_FADE_MS: u32 = 117;
const SCRIM_IN_MS: u32 = 300;
const SCALE_FROM: f64 = 0.8;
const EASE_SCALE: [f64; 4] = [0.21, 0.0, 0.07, 1.0];
const EASE_SCRIM: [f64; 4] = [0.25, 0.1, 0.35, 1.0];
const EASE_LINEAR: [f64; 4] = [0.0, 0.0, 1.0, 1.0];

const ART: [ImageRole; 3] = [ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster];
const EPISODE_ART: [ImageRole; 3] = [ImageRole::Still, ImageRole::Backdrop, ImageRole::Poster];

/// Pop-up width for a window of width `wide`: 930 max, never wider than `wide - 96`.
#[must_use]
pub(super) fn panel_wide(wide: f64) -> f64 {
    (wide - 2.0 * OUTER_SIDE).clamp(240.0, PANEL_WIDE)
}

/// The page of this title.
pub(super) fn address(title: TitleKey) -> String {
    format!(
        "{}{}-{}",
        contract::address::TITLE,
        title.kind().word(),
        title.id()
    )
}

/// How far the panel can be scrolled in this window: all of it that does not fit.
pub(super) fn travel(surface: &Surface, window: super::Window) -> f64 {
    let Some(detail) = &surface.detail else {
        return 0.0;
    };
    // The same layout that draws it, so the two cannot disagree about how tall it is.
    let mut scratch = Scene::new(surface.face(), window);
    panel(surface, &mut scratch, detail)
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene, detail: &TitleDetail) {
    let window = scene.window;
    // Trap clicks, Tab focus and VoiceOver strictly inside the pop-up while the page behind stays drawn.
    scene.trap_modal();

    let scrim_from = scene.parts.len();
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, window.wide, window.high),
            Ink::Black,
            Corner::Square,
        )
        .opacity(SCRIM_ALPHA)
        .touched(Touch::Does(Ask::Local(LocalMove::CloseTitle)))
        .saying(surface.text("say.close")),
    );
    scene.overs.push(Over {
        key: String::from("title-scrim"),
        first: scrim_from,
        count: 1,
        about: (window.wide / 2.0, window.high / 2.0),
        from: 1.0,
        moves: (0, 0),
        fades: (SCRIM_IN_MS, CLOSE_MS),
        curves: (EASE_SCRIM, EASE_LINEAR),
        moving: EASE_LINEAR,
        shadow: false,
    });

    let from = scene.parts.len();
    let travel = panel(surface, scene, detail);
    let down = surface.detail_down.clamp(0.0, travel);
    for part in &mut scene.parts[from..] {
        part.rect.y -= down;
    }
    if let Some(thumb) = &mut scene.thumb {
        thumb.y -= down;
    }

    // Round 36 cross, 16 from the top and trailing edge of the pop-up, always reachable while scrolling.
    let card = scene.parts[from].rect;
    let close = Rect::new(
        card.right() - CLOSE_INSET - CLOSE_SIZE,
        (card.y + CLOSE_INSET).max(CLOSE_INSET),
        CLOSE_SIZE,
        CLOSE_SIZE,
    );
    scene.add(
        Part::plate(close, Ink::Surface, Corner::Button)
            .touched(Touch::Does(Ask::Local(LocalMove::CloseTitle)))
            .saying(surface.text("say.close")),
    );
    let glyph_inset = (CLOSE_SIZE - CLOSE_GLYPH) / 2.0;
    scene.add(Part::glyph(
        Rect::new(
            close.x + glyph_inset,
            close.y + glyph_inset,
            CLOSE_GLYPH,
            CLOSE_GLYPH,
        ),
        Ink::Text,
        Glyph::Close,
    ));

    peek::rating(surface, scene, detail);
    report::draw(surface, scene, report::About::Title(detail.title));

    let still = surface.reduce_motion;
    scene.overs.push(Over {
        key: String::from("title-panel"),
        first: from,
        count: scene.parts.len() - from,
        about: (card.x + card.wide / 2.0, card.y.max(0.0)),
        from: if still { 1.0 } else { SCALE_FROM },
        moves: if still {
            (0, 0)
        } else {
            (OPEN_SCALE_MS, CLOSE_MS)
        },
        fades: (OPEN_FADE_MS, CLOSE_MS),
        curves: (EASE_LINEAR, EASE_LINEAR),
        moving: EASE_SCALE,
        shadow: true,
    });
}

fn picture(images: &[Image], roles: &[ImageRole]) -> Option<String> {
    super::browse::image_with_role(images, roles).map(|(url, _)| url)
}

/// Lay the pop-up out from `PANEL_TOP`, its card plate first, and say how far it can be scrolled.
fn panel(surface: &Surface, scene: &mut Scene, detail: &TitleDetail) -> f64 {
    let window = scene.window;
    let wide = panel_wide(window.wide);
    let x = (window.wide - wide) / 2.0;
    let art = wide * 9.0 / 16.0;
    let card_idx = scene.parts.len();
    // Placeholder height; written in once the body height is known. Clicking inside the pop-up
    // stops at this plate instead of closing through the dark scrim behind it.
    let card_top = Rect::new(x, PANEL_TOP, wide, art);
    scene.add(
        Part::plate(card_top, Ink::Surface, Corner::Panel)
            .touched(Touch::Does(Ask::Local(LocalMove::Noop))),
    );

    let inside = Rect::new(x + INSIDE, PANEL_TOP, (wide - 2.0 * INSIDE).max(120.0), 0.0);
    head(surface, scene, detail, card_top, inside);

    let mut y = PANEL_TOP + art + TO_FACTS;
    y += facts(surface, scene, detail, inside, y);
    // An open menu hangs over what is under it, so it is drawn last.
    let mut menu = None;
    if !detail.seasons.is_empty() {
        y += SECTION;
        let (high, opened) = episodes(surface, scene, detail, inside, y);
        y += high;
        menu = opened;
    }
    if !detail.more_like_this.is_empty() {
        y += SECTION;
        heading(
            scene,
            &surface.text("title.more_like"),
            inside,
            y,
            HEADING.1,
        );
        y += HEADING.1 + LIKE.1;
        y += like_this(scene, &detail.more_like_this, inside, y);
    }
    let foot = menu.map_or(y, |pick| season_menu(surface, scene, detail, pick).max(y));
    let card_bottom = foot + FOOT;
    scene.parts[card_idx].rect.high = card_bottom - PANEL_TOP;
    (card_bottom + PANEL_BOTTOM - window.high).max(0.0)
}

/// The 16:9 picture at the top of the pop-up, the title's lettering/name and the row of controls.
fn head(surface: &Surface, scene: &mut Scene, detail: &TitleDetail, all: Rect, inside: Rect) {
    let art = all.high;
    scene.add(Part::plate(all, Ink::Raised, Corner::PanelHead));
    if let Some((url, role)) =
        super::browse::image_for_width(&detail.images, &ART, scene.window.drawn_px(all.wide))
    {
        // Held by its top: faces are up there. Poster-only art fits whole (`contain`).
        scene.add(
            Part::picture(all, Corner::PanelHead, url)
                .keeping(0.0)
                .fitted(role == ImageRole::Poster)
                .saying(detail.name.clone()),
        );
    }
    // Smooth fade into the pop-up's `surface` ground; extends 1 px past the picture's foot so no
    // hairline appears on fractional display scales.
    let under = art * SHADE_UNDER;
    scene.add(Part::scrim(
        Rect::new(all.x, all.bottom() - under, all.wide, under + 1.0),
        Ink::Surface,
        Corner::Square,
        ScrimDir::BottomToTop,
        1.0,
        0.0,
    ));

    let controls = all.bottom() - UNDER_CONTROLS - PLAY;
    let foot = controls - OVER_CONTROLS;
    if let Some(url) = picture(&detail.images, &[ImageRole::Logo]) {
        let (across, high) = LETTERING;
        let rect = Rect::new(inside.x, foot - high, across.min(inside.wide), high);
        scene.add(Part::lettering(rect, url, detail.name.clone()));
    } else {
        let size = (all.wide * 0.05).clamp(28.0, NAME.0);
        let line = size * NAME.1 / NAME.0;
        let across = NAME_WIDE.min(inside.wide);
        let rows = lines_of(&detail.name, size, 800, across, 2);
        let high = line * rows as f64;
        let mut name = Part::words(
            Rect::new(inside.x, foot - high, across, high),
            Ink::Text,
            detail.name.clone(),
            size,
            800,
        )
        .displayed();
        if rows > 1 {
            name = name.leading(line);
        }
        scene.add(name);
    }

    let mut x = main_button(surface, scene, detail, inside.x, controls) + BESIDE_PLAY;
    let disc_y = controls + (PLAY - DISC) / 2.0;
    let title = detail.title;
    let mut next = || {
        let rect = Rect::new(x, disc_y, DISC, DISC);
        x += DISC + BETWEEN;
        rect
    };
    peek::list_disc(surface, scene, next(), title, Some(detail));
    peek::thumb_disc(surface, scene, next(), Some(detail));
    // A saved copy of this title for the profile in use plays from here: one more disc in the line.
    let episode = detail.resume.as_ref().and_then(|r| r.episode.clone());
    if let Some(scope) = surface.active_download_scope()
        && surface.is_downloaded(title, episode.as_ref())
    {
        let ask = Ask::PlayDownload {
            scope,
            title,
            episode,
        };
        let says = surface.text("player.open_download");
        let rect = next();
        disc(scene, rect.x, rect.y, Glyph::Download, says, ask);
    }
    // Across from the row: something is wrong with this title.
    if surface.may_report() {
        let says = surface.text("report.problem");
        let about = report::About::Title(title);
        let ask = Ask::Local(LocalMove::Report(report::ReportMove::Open(about)));
        let foot = all.bottom() - FLAG_FOOT - DISC;
        disc(scene, inside.right() - DISC, foot, Glyph::Flag, says, ask);
    }
}

/// Play, or the reminder for a title that is not out yet. Gives back where it ends.
fn main_button(surface: &Surface, scene: &mut Scene, detail: &TitleDetail, x: f64, y: f64) -> f64 {
    let (size, weight) = (PLAY_TEXT, 600);
    let coming = detail.available_from.as_ref();
    let (word, ask) = if coming.is_some() {
        let word = if detail.reminder_set {
            "remind.set"
        } else {
            "remind.me"
        };
        let command = Command::Remind {
            title: detail.title,
            on: !detail.reminder_set,
        };
        (word, Ask::Act(Action::Command { command }))
    } else {
        let resuming = detail.resume.as_ref().is_some_and(|r| r.position_s > 0);
        let play = Action::Play {
            title: detail.title,
            episode: detail.resume.as_ref().and_then(|r| r.episode.clone()),
        };
        let word = if resuming {
            "title.resume"
        } else {
            "common.play"
        };
        (word, Ask::Act(play))
    };
    let word = surface.text(word);
    let long = wide_of(&word, size, weight);
    let icon = 24.0;
    let at = if coming.is_some() {
        28.0
    } else {
        24.0 + icon + 8.0
    };
    let button = Rect::new(x, y, at + long + 28.0, PLAY);
    scene.add(
        Part::plate(button, Ink::Text, Corner::Button)
            .touched(Touch::Does(ask))
            .saying(word.clone()),
    );
    if coming.is_none() {
        scene.add(Part::glyph(
            Rect::new(x + 24.0, y + (PLAY - icon) / 2.0, icon, icon),
            Ink::Background,
            Glyph::Play,
        ));
    }
    scene.add(Part::words(
        Rect::new(x + at, y, long + 4.0, PLAY),
        Ink::Background,
        word,
        size,
        weight,
    ));
    let Some(day) = coming else {
        return button.right();
    };
    let Some((formatted, with_year)) = surface.readable_coming_day(day.as_str()) else {
        return button.right();
    };
    let Some(says) = surface.filled("gate.coming", "date", &formatted) else {
        return button.right();
    };
    let day_tag = if with_year {
        day.as_str().to_owned()
    } else {
        format!("soon:{}", day.as_str())
    };
    let long = wide_of(&says, BODY.0, 500);
    let line = Rect::new(button.right() + BESIDE_PLAY, y, long + 4.0, PLAY);
    scene.add(
        Part::words(line, Ink::Text, says, BODY.0, 500)
            .opacity(0.78)
            .on_day(&day_tag),
    );
    line.x + long - 4.0
}

/// One round control of this page: see through grey.
fn disc(scene: &mut Scene, x: f64, y: f64, mark: Glyph, says: String, ask: Ask) {
    peek::Disc {
        rect: Rect::new(x, y, DISC, DISC),
        mark,
        chosen: false,
        says,
        ask: Some(ask),
    }
    .draw(scene, GREY);
}

/// Format a localized credit line (`"Starring: {names}"`) into `(full_text, utf16_from, utf16_len)`
/// so the label draws in muted ink and the joined names draw in regular text ink.
fn credit_line(template: &str, names: &[String]) -> Option<(String, usize, usize)> {
    let joined = names
        .iter()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    if joined.is_empty() {
        return None;
    }
    let (prefix, suffix) = template.split_once("{names}").unwrap_or(("", ""));
    let from = prefix.encode_utf16().count();
    let long = joined.encode_utf16().count();
    Some((format!("{prefix}{joined}{suffix}"), from, long))
}

/// What a title is, beside what kind of title it is. Gives back how tall the two are.
fn facts(surface: &Surface, scene: &mut Scene, detail: &TitleDetail, inside: Rect, y: f64) -> f64 {
    let (share, apart) = STORY;
    let cast = credit_line(&surface.text("title.starring"), &detail.cast);
    let maker_key = match detail.title.kind() {
        TitleKind::Tv => "title.created_by",
        _ => "title.directed_by",
    };
    let makers = credit_line(&surface.text(maker_key), &detail.made_by);
    let has_meta = !detail.genres.is_empty() || cast.is_some() || makers.is_some();
    let two = scene.window.wide >= 720.0 && has_meta;
    let left = if two {
        (inside.wide - apart) * share
    } else {
        inside.wide
    };
    let mut said = Vec::new();
    said.extend(detail.year.map(|year| surface.in_digits(&year.to_string())));
    if !detail.seasons.is_empty() {
        said.extend(surface.seasons(detail.seasons.len()));
    } else if let Some(minutes) = detail.runtime_min {
        said.push(length(surface, minutes));
    }
    scene.add(
        Part::words(
            Rect::new(inside.x, y, left, BODY.1),
            Ink::Text,
            said.join(" · "),
            BODY.0,
            500,
        )
        .opacity(0.78)
        .then_ticket(detail.age.as_ref().map(|mark| Ticket::new(mark, 14.0))),
    );
    let mut high = BODY.1;
    let about = detail
        .overview
        .as_deref()
        .map(str::trim)
        .unwrap_or_default();
    if !about.is_empty() {
        let tall = lines_of(about, BODY.0, 400, left, 40) as f64 * BODY.1;
        scene.add(
            Part::words(
                Rect::new(inside.x, y + high + 14.0, left, tall),
                Ink::Text,
                about,
                BODY.0,
                400,
            )
            .leading(BODY.1),
        );
        high += 14.0 + tall;
    }
    let line = 24.0;
    let credit_leading = 22.0;
    let credit_gap = 8.0;
    let (x, mut at) = if two {
        (inside.x + left + apart, y)
    } else {
        (inside.x, y + high + 16.0)
    };
    let col_wide = (inside.right() - x).max(0.0);
    let mut had_meta_item = false;
    if !detail.genres.is_empty() {
        for genre in &detail.genres {
            let rect = Rect::new(x, at, col_wide, line);
            scene.add(Part::words(rect, Ink::Text, genre.clone(), 14.0, 400));
            at += line;
        }
        had_meta_item = true;
    }
    for credit in [cast, makers].into_iter().flatten() {
        let (full, from, long) = credit;
        if had_meta_item {
            at += credit_gap;
        }
        let tall = lines_of(&full, 14.0, 400, col_wide, 20) as f64 * credit_leading;
        scene.add(
            Part::words(
                Rect::new(x, at, col_wide, tall),
                Ink::Muted,
                full,
                14.0,
                400,
            )
            .leading(credit_leading)
            .marked(vec![Stretch {
                from,
                long,
                link: false,
                plain: true,
            }]),
        );
        at += tall;
        had_meta_item = true;
    }
    if !has_meta { high } else { high.max(at - y) }
}

fn heading(scene: &mut Scene, words: &str, inside: Rect, y: f64, high: f64) {
    let rect = Rect::new(inside.x, y, inside.wide, high);
    scene.add(Part::words(rect, Ink::Text, words, HEADING.0, 500));
}

impl Surface {
    fn season_word(&self, number: u32) -> String {
        self.filled(
            "title.season.number",
            "n",
            &self.in_digits(&number.to_string()),
        )
        .unwrap_or_else(|| number.to_string())
    }

    /// How many seasons there are, in words.
    pub(super) fn seasons(&self, many: usize) -> Option<String> {
        let key = if many == 1 {
            "title.season.one"
        } else {
            "title.season.many"
        };
        self.filled(key, "n", &self.in_digits(&many.to_string()))
    }

    fn season_open(&self, detail: &TitleDetail) -> u32 {
        self.detail_season_num
            .filter(|n| detail.seasons.iter().any(|s| s.number == *n))
            .or_else(|| detail.seasons.first().map(|s| s.number))
            .unwrap_or(1)
    }
}

/// The episodes of one season under their heading, with the season's own box across from it. Gives
/// back how tall the whole is, and where the box is when its menu is open.
fn episodes(
    surface: &Surface,
    scene: &mut Scene,
    detail: &TitleDetail,
    inside: Rect,
    top: f64,
) -> (f64, Option<Rect>) {
    let (picks, box_high) = (detail.seasons.len() > 1, 40.0);
    let row = if picks { box_high } else { HEADING.1 };
    heading(
        scene,
        &surface.text("title.episodes_more"),
        inside,
        top,
        row,
    );
    let mut open = None;
    let number = surface.season_open(detail);
    if picks {
        let (size, weight) = (15.0, 500);
        // As wide as the longest of them, so it does not move when another is picked.
        let long = detail
            .seasons
            .iter()
            .map(|season| wide_of(&surface.season_word(season.number), size, weight))
            .fold(0.0, f64::max);
        let wide = 16.0 + long + 40.0;
        let pick = Rect::new(inside.right() - wide, top, wide, box_high);
        scene.add(
            Part::plate(pick, Ink::Quiet, Corner::Button)
                .opacity(GREY)
                .touched(Touch::Does(Ask::Local(LocalMove::ToggleSeasonMenu)))
                .saying(surface.season_word(number)),
        );
        let words = Rect::new(pick.x + 16.0, pick.y, long + 4.0, box_high);
        scene.add(Part::words(
            words,
            Ink::Text,
            surface.season_word(number),
            size,
            weight,
        ));
        let caret = Rect::new(pick.right() - 36.0, pick.y + 8.0, 24.0, 24.0);
        scene.add(Part::glyph(caret, Ink::Text, Glyph::Caret));
        open = surface.detail_season_menu_open.then_some(pick);
    }
    let mut y = top + row + 14.0;
    if let Some(season) = surface
        .detail_season
        .as_ref()
        .filter(|s| s.number == number)
    {
        let line = |scene: &mut Scene, y: f64| {
            let line = Rect::new(inside.x, y, inside.wide, 1.0);
            scene.add(Part::plate(line, Ink::Text, Corner::Square).opacity(0.12));
        };
        for place in 0..season.episodes.len() {
            line(scene, y);
            y += 1.0;
            y += episode(surface, scene, detail, season, place, inside, y);
        }
        line(scene, y);
        y += 1.0;
    }
    (y - top, open)
}

/// One episode: its number, its picture, its name across from its length, and what happens in it.
fn episode(
    surface: &Surface,
    scene: &mut Scene,
    detail: &TitleDetail,
    season: &Season,
    place: usize,
    inside: Rect,
    y: f64,
) -> f64 {
    let episode = &season.episodes[place];
    let shot = super::browse::image_for_width(
        &episode.images,
        &EPISODE_ART,
        scene.window.drawn_px(STILL.0),
    );
    let still_at = inside.x + NUMBER;
    let (beside, most) = WORDS;
    let words_at = if shot.is_some() {
        still_at + STILL.0 + beside
    } else {
        still_at
    };
    let words_wide = (inside.right() - EPISODE_AIR - words_at).max(40.0);
    let about_wide = words_wide.min(most);
    let about = episode.overview.as_deref().unwrap_or_default();
    let about_high = if about.is_empty() {
        0.0
    } else {
        6.0 + lines_of(about, 14.0, 400, about_wide, 2) as f64 * 20.0
    };
    let words_high = 20.0 + about_high;
    let high = words_high.max(STILL.1) + 2.0 * EPISODE_AIR;

    let number = surface.in_digits(&episode.number.to_string());
    let says = surface.filled("title.episode", "n", &number).map_or_else(
        || episode.name.clone(),
        |word| format!("{word}: {}", episode.name),
    );
    let play = Action::Play {
        title: detail.title,
        episode: Some(EpisodeRef {
            season: season.number,
            episode: episode.number,
        }),
    };
    scene.add(
        Part::plate(
            Rect::new(inside.x, y, inside.wide, high),
            Ink::Raised,
            Corner::Square,
        )
        .opacity(0.0)
        .touched(Touch::Does(Ask::Act(play)))
        .saying(says),
    );
    let middle = y + high / 2.0;
    scene.add(
        Part::words(
            Rect::new(inside.x, middle - 13.0, NUMBER, 26.0),
            Ink::Muted,
            number,
            22.0,
            500,
        )
        .middle(),
    );
    if let Some((url, role)) = shot {
        let rect = Rect::new(still_at, middle - STILL.1 / 2.0, STILL.0, STILL.1);
        scene.add(Part::plate(rect, Ink::Raised, Corner::Field));
        scene.add(Part::picture(rect, Corner::Field, url).fitted(role == ImageRole::Poster));
        if let Some(percent) = episode.percent.filter(|&p| p > 0) {
            let bar = Rect::new(rect.x, rect.bottom() - 4.0, rect.wide, 4.0);
            scene.add(Part::plate(bar, Ink::Text, Corner::Square).opacity(0.12));
            let seen = Rect::new(
                bar.x,
                bar.y,
                bar.wide * f64::from(percent.min(100)) / 100.0,
                bar.high,
            );
            scene.add(Part::plate(seen, Ink::Accent, Corner::Square));
        }
    }
    let top = middle - words_high / 2.0;
    let mut name_wide = words_wide;
    if let Some(minutes) = episode.runtime_min {
        let long = length(surface, minutes);
        let wide = wide_of(&long, 14.0, 400) + 4.0;
        name_wide -= wide + WORDS.0;
        let rect = Rect::new(words_at + words_wide - wide, top, wide, 20.0);
        scene.add(Part::words(rect, Ink::Muted, long, 14.0, 400).ending());
    }
    scene.add(Part::words(
        Rect::new(words_at, top, name_wide.max(40.0), 20.0),
        Ink::Text,
        episode.name.clone(),
        16.0,
        600,
    ));
    if !about.is_empty() {
        scene.add(
            Part::words(
                Rect::new(words_at, top + 26.0, about_wide, about_high - 6.0),
                Ink::Muted,
                about,
                14.0,
                400,
            )
            .leading(20.0),
        );
    }
    high
}

/// Every season, under the box that opened the list. Gives back where the list ends.
fn season_menu(surface: &Surface, scene: &mut Scene, detail: &TitleDetail, pick: Rect) -> f64 {
    let (row, pad) = (36.0, 5.0);
    let wide = pick.wide.max(186.0);
    let menu = Rect::new(
        pick.right() - wide,
        pick.bottom() + 6.0,
        wide,
        2.0 * pad + row * detail.seasons.len() as f64,
    );
    let number = surface.season_open(detail);
    scene.add(Part::plate(menu, Ink::Raised, Corner::Card).border(Ink::Text, 0.12, 1.0));
    let mut y = menu.y + pad;
    for season in &detail.seasons {
        let on = season.number == number;
        let word = surface.season_word(season.number);
        let rect = Rect::new(menu.x + pad, y, menu.wide - 2.0 * pad, row);
        scene.add(
            Part::plate(rect, Ink::Text, Corner::Field)
                .opacity(0.0)
                .touched(Touch::Does(Ask::Local(LocalMove::SelectSeason(
                    season.number,
                ))))
                .saying(word.clone()),
        );
        let words = Rect::new(rect.x + 12.0, y, (rect.wide - 48.0).max(40.0), row);
        scene.add(Part::words(
            words,
            Ink::Text,
            word,
            15.0,
            if on { 600 } else { 400 },
        ));
        if on {
            let tick = Rect::new(rect.right() - 28.0, y + 10.0, 16.0, 16.0);
            scene.add(Part::glyph(tick, Ink::Text, Glyph::Check));
        }
        y += row;
    }
    menu.bottom()
}

/// The titles like this one, in as many columns as keep each at its least width.
fn like_this(scene: &mut Scene, tiles: &[Tile], inside: Rect, top: f64) -> f64 {
    let (most, gap) = LIKE;
    let across = if scene.window.wide < 720.0 { 2.0 } else { most };
    let wide = (inside.wide - gap * (across - 1.0)) / across;
    let high = wide * 9.0 / 16.0;
    let (mut x, mut y, mut place) = (inside.x, top, 0.0);
    for tile in tiles {
        if place >= across {
            (x, y, place) = (inside.x, y + high + gap, 0.0);
        }
        let rect = Rect::new(x, y, wide, high);
        scene.add(
            Part::plate(rect, Ink::Raised, Corner::Card)
                .touched(Touch::Does(Ask::Go(address(tile.title))))
                .saying(tile.name.clone()),
        );
        if let Some((url, role)) = super::browse::image_for_width(
            &tile.images,
            &super::browse::CARD_ROLES,
            scene.window.drawn_px(rect.wide),
        ) {
            scene.add(
                Part::picture(rect, Corner::Card, url)
                    .fitted(role == ImageRole::Poster)
                    .saying(tile.name.clone()),
            );
            if !super::browse::says_its_name(role) {
                super::browse::draw_wide_card_overlay(scene, rect, tile, false);
            }
        } else {
            let words = Rect::new(x + 8.0, y, wide - 16.0, high);
            scene.add(Part::words(words, Ink::Text, tile.name.clone(), 15.0, 600).middle());
        }
        x += wide + gap;
        place += 1.0;
    }
    y + high - top
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surfaces::reading::{flat, source};

    /// The web draws this pop-up in a wide window, and its sheet states every number of it: each
    /// is written here from this file's own, so neither can move alone.
    #[test]
    fn the_web_s_sheet_draws_the_same_title_page() {
        let css = flat(&source("apps/web/style.css"));
        let page = css
            .split_once("html:has(.scrim:not(.leaving)) { overflow: hidden; }")
            .expect("the title pop-up of a wide window")
            .1;
        let px = |n: f64| format!("{n}px");
        let scrim_pct = (SCRIM_ALPHA * 100.0).round() as u32;
        for says in [
            format!("padding: 0 {};", px(OUTER_SIDE)),
            format!("margin: {} auto;", px(PANEL_TOP)),
            format!("background: rgb(0 0 0 / {scrim_pct}%);"),
            format!("width: min({}, 100%);", px(PANEL_WIDE)),
            "border-radius: var(--radius-panel); background: var(--surface);".to_owned(),
            format!(
                "top: {0}; inset-inline: auto; z-index: 5; display: grid; place-items: center; width: {1}; height: {1}; margin-top: {0}; margin-bottom: -{2}; margin-inline: auto {0};",
                px(CLOSE_INSET),
                px(CLOSE_SIZE),
                px(CLOSE_INSET + CLOSE_SIZE)
            ),
            format!("width: {0}; height: {0};", px(CLOSE_GLYPH)),
            "aspect-ratio: 16 / 9;".to_owned(),
            format!("transparent {}%);", (SHADE_UNDER * 100.0).round() as u32),
            format!("padding: 0 {} {};", px(INSIDE), px(UNDER_CONTROLS)),
            format!(
                "bottom: {}; inset-inline-end: {}; width: {2}; height: {2};",
                px(FLAG_FOOT),
                px(INSIDE),
                px(DISC)
            ),
            format!(
                "max-width: {}; font-size: {}; line-height: {};",
                px(NAME_WIDE),
                px(NAME.0),
                px(NAME.1)
            ),
            format!(
                "max-width: {}; max-height: {};",
                px(LETTERING.0),
                px(LETTERING.1)
            ),
            format!(".row-of-buttons {{ margin-top: {}; }}", px(OVER_CONTROLS)),
            format!(
                "min-height: {}; margin-inline-end: {}; padding: 0 28px; font-size: {};",
                px(PLAY),
                px(BESIDE_PLAY - BETWEEN),
                px(PLAY_TEXT)
            ),
            format!("& .disc {{ width: {0}; height: {0}; }}", px(DISC)),
            format!(
                "gap: {}; padding: {} {} {};",
                px(SECTION),
                px(TO_FACTS),
                px(INSIDE),
                px(FOOT)
            ),
            format!("line-height: {};", px(HEADING.1)),
            format!(
                "repeat({}, 1fr); gap: {}; margin-top: -{};",
                LIKE.0,
                px(LIKE.1),
                px(SECTION - LIKE.1)
            ),
            format!(
                "minmax(0, {}fr) minmax(0, {}fr)",
                (STORY.0 * 100.0).round() as u32,
                ((1.0 - STORY.0) * 100.0).round() as u32
            ),
            format!("gap: {}; padding-bottom: 0;", px(STORY.1)),
            format!(
                "padding-block: {0}; padding-inline: 0 {0};",
                px(EPISODE_AIR)
            ),
            format!(".episode-number {{ width: {};", px(NUMBER)),
            format!(".episode-thumb {{ width: {};", px(STILL.0)),
            format!("margin-inline-start: {};", px(WORDS.0)),
            format!("max-width: {};", px(WORDS.1)),
            format!(
                "modal-in-scale {OPEN_SCALE_MS}ms cubic-bezier({}, {}, {}, {}) backwards, modal-in-fade {OPEN_FADE_MS}ms linear backwards",
                EASE_SCALE[0], EASE_SCALE[1], EASE_SCALE[2], EASE_SCALE[3]
            ),
            format!(
                "modal-scrim-in {SCRIM_IN_MS}ms cubic-bezier({}, {}, {}, {}) backwards",
                EASE_SCRIM[0], EASE_SCRIM[1], EASE_SCRIM[2], EASE_SCRIM[3]
            ),
            format!(
                "modal-out-scale {CLOSE_MS}ms cubic-bezier({}, {}, {}, {}) forwards, modal-out-fade {CLOSE_MS}ms linear forwards",
                EASE_SCALE[0], EASE_SCALE[1], EASE_SCALE[2], EASE_SCALE[3]
            ),
        ] {
            assert!(page.contains(&says), "the web's sheet does not say: {says}");
        }
        assert!(css.contains(&format!("transform: scale({SCALE_FROM});")));
    }

    #[test]
    fn popup_holds_page_behind_without_rebuilding_restores_focus_and_scroll_and_supports_back() {
        use crate::host::{Turn, WIRE};
        use crate::surfaces::{Face, Window};
        use contract::core_msg::{RouteTarget, SessionState, SessionView, Target, View};
        use contract::screen::{NavItem, Screen, ScreenName, Section, SectionKind};

        let window = Window::new(1440.0, 900.0);
        let mut surface = Surface::new();
        let make_tile = |id: u32, name: &str| Tile {
            title: TitleKey::new(TitleKind::Movie, id).unwrap(),
            name: name.to_owned(),
            images: vec![
                Image {
                    role: ImageRole::Backdrop,
                    url: format!("https://img.example/w500/{id}.jpg"),
                    width: Some(500),
                },
                Image {
                    role: ImageRole::Backdrop,
                    url: format!("https://img.example/w1280/{id}.jpg"),
                    width: Some(1280),
                },
            ],
            tags: Vec::new(),
            badges: Vec::new(),
            percent: None,
            episode: None,
        };
        let rows: Vec<Section> = (0..6_u32)
            .map(|r| Section {
                id: format!("row-{r}"),
                kind: SectionKind::Row,
                title: Some(format!("Row {r}")),
                notice: None,
                tiles: (1..=6_u32)
                    .map(|c| make_tile(r * 10 + c, &format!("Film {r}-{c}")))
                    .collect(),
                cursor: None,
            })
            .collect();
        let screen = Screen {
            name: ScreenName::Films,
            sections: rows,
            cursor: None,
            ttl_s: 60,
            refresh_on: Vec::new(),
        };
        let mut init = Turn::default();
        init.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some(String::from("u1")),
                profile: Some(String::from("p1")),
                email: None,
                scope: None,
                expires_at_ms: None,
                ended: None,
            }),
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Films),
                genre: None,
                title: None,
                episode: None,
                code: None,
                next: None,
            }),
            ..View::default()
        });
        init.pages.push(contract::core_msg::ScreenBody {
            request: String::from("films"),
            body: WIRE.write(&screen).unwrap(),
            stale: false,
        });
        surface.nav = vec![
            NavItem {
                id: String::from("home"),
                screen: ScreenName::Home,
                genre: None,
                label: String::from("Home"),
            },
            NavItem {
                id: String::from("films"),
                screen: ScreenName::Films,
                genre: None,
                label: String::from("Films"),
            },
        ];
        surface.apply(&init);
        surface.wheel(window, 260.0);
        let held_down = surface.down;
        assert!(held_down > 200.0);

        // Initial layout of Films builds the rows once.
        let browse_scene = surface.draw(window);
        assert_eq!(surface.browse_layout_count(), 1);
        let target_tile_idx = browse_scene
            .parts
            .iter()
            .position(|p| p.says == "Film 1-2" && p.touch.is_some())
            .expect("target tile on Films");
        let tile_rect = browse_scene.parts[target_tile_idx].rect;

        // Click the tile to open Movie 12.
        let asks = surface.click(
            window,
            tile_rect.x + tile_rect.wide / 2.0,
            tile_rect.y + tile_rect.high / 2.0,
        );
        assert_eq!(asks, vec![Ask::Go(String::from("/title/movie-12"))]);
        let layouts_before_open = surface.browse_layout_count();

        let route_title = |id: u32| Turn {
            views: vec![View {
                route: Some(RouteTarget {
                    target: Target::Title,
                    screen: None,
                    genre: None,
                    title: Some(TitleKey::new(TitleKind::Movie, id).unwrap()),
                    episode: None,
                    code: None,
                    next: None,
                }),
                ..View::default()
            }],
            ..Turn::default()
        };
        surface.apply(&route_title(12));
        let detail_a = TitleDetail {
            title: TitleKey::new(TitleKind::Movie, 12).unwrap(),
            name: String::from("Film 1-2"),
            year: Some(2026),
            overview: Some(String::from("First movie.")),
            age: None,
            genres: vec![String::from("Drama")],
            cast: vec![String::from("Actor A")],
            made_by: vec![String::from("Director A")],
            images: vec![
                Image {
                    role: ImageRole::Backdrop,
                    url: String::from("https://img.example/w500/12.jpg"),
                    width: Some(500),
                },
                Image {
                    role: ImageRole::Backdrop,
                    url: String::from("https://img.example/w1280/12.jpg"),
                    width: Some(1280),
                },
            ],
            seasons: Vec::new(),
            runtime_min: Some(110),
            in_list: false,
            available_from: None,
            reminder_set: false,
            rating: None,
            resume: None,
            more_like_this: vec![
                make_tile(99, "Like One"),
                make_tile(100, "Like Two"),
                make_tile(101, "Like Three"),
            ],
        };
        let mut detail_turn = Turn::default();
        detail_turn.replies.push(crate::host::Reply {
            request: String::from("surface.detail:movie:12"),
            status: 200,
            elapsed_ms: 5,
            body: WIRE.write(&detail_a).unwrap().as_bytes().to_vec(),
        });
        surface.apply(&detail_turn);

        // Opening and scrolling the pop-up MUST NOT rebuild the rows behind it.
        let modal_scene = surface.draw(window);
        assert_eq!(
            surface.browse_layout_count(),
            layouts_before_open,
            "opening title pop-up must not re-layout rows behind"
        );
        // Page behind (Films rows) is still drawn under the 70% black scrim, and not reachable by Tab.
        assert!(modal_scene.says("Row 0"));
        assert!(modal_scene.says("Film 1-2"));
        assert_eq!(modal_scene.overs.len(), 2);
        assert_eq!(modal_scene.overs[0].key, "title-scrim");
        assert_eq!(modal_scene.overs[1].key, "title-panel");
        assert_eq!(modal_scene.overs[1].from, SCALE_FROM);
        // Panel is 930 wide, centered at x=255, y=32.
        let card = modal_scene.parts[modal_scene.overs[1].first].rect;
        assert_eq!(card.wide, 930.0);
        assert_eq!(card.x, 255.0);
        assert_eq!(card.y, 32.0);
        // Right-sized backdrop for 930 wide chooses w1280 (not w500).
        let pic_urls: Vec<&str> = modal_scene.parts[modal_scene.overs[1].first..]
            .iter()
            .filter_map(|p| match &p.mark {
                super::super::scene::Mark::Picture { url } => Some(url.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(pic_urls[0], "https://img.example/w1280/12.jpg");
        // Tab stays strictly inside the modal (no browse parts before scrim are reachable).
        let scrim_idx = modal_scene.overs[0].first;
        assert!(
            modal_scene.parts[..scrim_idx]
                .iter()
                .all(|p| !p.reachable()),
            "nothing behind the modal may be Tab-reachable"
        );
        // Scroll the modal; page behind scroll stays untouched and rows are not rebuilt.
        surface.wheel(window, 120.0);
        let scrolled_scene = surface.draw(window);
        assert_eq!(surface.browse_layout_count(), layouts_before_open);
        assert_eq!(surface.down, held_down);
        // Close button stays pinned at y >= 16 while scrolled.
        let close_part = scrolled_scene
            .parts
            .iter()
            .rev()
            .find(|p| p.touch == Some(Touch::Does(Ask::Local(LocalMove::CloseTitle))))
            .expect("close button");
        assert!(close_part.rect.y >= CLOSE_INSET - 0.01);
        assert_eq!(close_part.rect.wide, CLOSE_SIZE);

        // Clicking a More Like This title replaces the pop-up content; Back returns to Film 1-2.
        let mlt_asks = surface.does(Ask::Go(String::from("/title/movie-99")));
        assert_eq!(mlt_asks, vec![Ask::Go(String::from("/title/movie-99"))]);
        surface.apply(&route_title(99));
        let back_asks = surface.key("Back");
        assert_eq!(back_asks, vec![Ask::Go(String::from("/title/movie-12"))]);
        surface.apply(&route_title(12));

        // Clicking the dark scrim outside the 930 panel closes straight to Films (the page behind).
        let films_addr = contract::address::of_screen(ScreenName::Films, None);
        let scrim_asks = surface.click(window, 20.0, 200.0);
        assert_eq!(scrim_asks, vec![Ask::Go(films_addr.clone())]);
        // Applying the return route restores Films scroll and returns focus to the opener tile.
        let mut back_turn = Turn::default();
        back_turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Films),
                genre: None,
                title: None,
                episode: None,
                code: None,
                next: None,
            }),
            ..View::default()
        });
        surface.apply(&back_turn);
        assert_eq!(surface.face(), Face::Browse);
        assert!((surface.down - held_down).abs() < 0.01);
        assert_eq!(surface.focus, Some(target_tile_idx));
        let after_close = surface.draw(window);
        assert_eq!(surface.browse_layout_count(), layouts_before_open);
        assert!(after_close.parts[target_tile_idx].focused);

        // Re-open via tile and close via Escape: also returns straight to Films with scroll & focus held.
        surface.does(Ask::Go(String::from("/title/movie-12")));
        surface.apply(&route_title(12));
        surface.apply(&detail_turn);
        let esc_asks = surface.key("Escape");
        assert_eq!(esc_asks, vec![Ask::Go(films_addr)]);
        surface.apply(&back_turn);
        assert!((surface.down - held_down).abs() < 0.01);
        assert_eq!(surface.focus, Some(target_tile_idx));

        // Reduce Motion keeps fades only (scale stays 1.0, move duration 0).
        surface.set_reduce_motion(true);
        surface.apply(&route_title(12));
        surface.apply(&detail_turn);
        let reduced = surface.draw(window);
        assert_eq!(reduced.overs[1].from, 1.0);
        assert_eq!(reduced.overs[1].moves, (0, 0));
        assert_eq!(reduced.overs[1].fades, (OPEN_FADE_MS, CLOSE_MS));
    }

    #[test]
    fn opening_title_directly_requests_home_behind_and_mirrors_in_rtl() {
        use crate::host::Turn;
        use crate::surfaces::Window;
        use contract::core_msg::{RouteTarget, SessionState, SessionView, Target, View};

        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some(String::from("u1")),
                profile: Some(String::from("p1")),
                email: None,
                scope: None,
                expires_at_ms: None,
                ended: None,
            }),
            route: Some(RouteTarget {
                target: Target::Title,
                screen: None,
                genre: None,
                title: Some(TitleKey::new(TitleKind::Movie, 77).unwrap()),
                episode: None,
                code: None,
                next: None,
            }),
            ..View::default()
        });
        let asks = surface.apply(&turn);
        assert!(
            asks.iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/screens/home")),
            "direct /title/... must fetch Home behind it; got {asks:?}"
        );

        // RTL mirrors the cross to the top-left of the pop-up.
        surface.rtl = true;
        surface.detail = Some(TitleDetail {
            title: TitleKey::new(TitleKind::Movie, 77).unwrap(),
            name: String::from("Signal"),
            year: Some(2026),
            overview: None,
            age: None,
            genres: Vec::new(),
            cast: Vec::new(),
            made_by: Vec::new(),
            images: Vec::new(),
            seasons: Vec::new(),
            runtime_min: Some(90),
            in_list: false,
            available_from: None,
            reminder_set: false,
            rating: None,
            resume: None,
            more_like_this: Vec::new(),
        });
        let window = Window::new(1440.0, 900.0);
        let scene = surface.draw(window);
        let card = scene.parts[scene.overs[1].first].rect;
        let close = scene
            .parts
            .iter()
            .rev()
            .find(|p| p.touch == Some(Touch::Does(Ask::Local(LocalMove::CloseTitle))))
            .expect("close button in RTL");
        assert!((close.rect.x - (card.x + CLOSE_INSET)).abs() < 0.01);
    }

    #[test]
    fn title_page_draws_cast_and_makers_for_film_and_series() {
        use crate::surfaces::Window;
        use contract::core_msg::Target;

        let window = Window::new(1440.0, 900.0);

        // Film: Directed by + Starring, even when genres is empty.
        let mut film_surface = Surface::new();
        super::super::tests::route(&mut film_surface, Target::Title);
        film_surface.detail = Some(TitleDetail {
            title: TitleKey::new(TitleKind::Movie, 100).expect("valid movie key"),
            name: String::from("Harbor Signal"),
            year: Some(2026),
            overview: Some(String::from("A maritime broadcast.")),
            age: None,
            genres: Vec::new(),
            cast: vec![String::from("Player 0"), String::from("Player 5")],
            made_by: vec![String::from("Director 2")],
            images: Vec::new(),
            seasons: Vec::new(),
            runtime_min: Some(112),
            in_list: false,
            available_from: None,
            reminder_set: false,
            rating: None,
            resume: None,
            more_like_this: Vec::new(),
        });
        let film_scene = film_surface.draw(window);
        assert!(film_scene.says("Starring: Player 0, Player 5"));
        assert!(film_scene.says("Directed by: Director 2"));
        assert!(!film_scene.says("Created by: Director 2"));
        assert!(film_scene.outside().is_empty());

        // Series: Created by + Starring alongside genres.
        let mut tv_surface = Surface::new();
        super::super::tests::route(&mut tv_surface, Target::Title);
        tv_surface.detail = Some(TitleDetail {
            title: TitleKey::new(TitleKind::Tv, 117).expect("valid tv key"),
            name: String::from("Breakwater"),
            year: Some(2025),
            overview: Some(String::from("An episodic thriller.")),
            age: None,
            genres: vec![String::from("Drama"), String::from("Mystery")],
            cast: vec![String::from("Player 2"), String::from("Player 7")],
            made_by: vec![String::from("Director 5")],
            images: Vec::new(),
            seasons: Vec::new(),
            runtime_min: None,
            in_list: false,
            available_from: None,
            reminder_set: false,
            rating: None,
            resume: None,
            more_like_this: Vec::new(),
        });
        let tv_scene = tv_surface.draw(window);
        assert!(tv_scene.says("Drama"));
        assert!(tv_scene.says("Starring: Player 2, Player 7"));
        assert!(tv_scene.says("Created by: Director 5"));
        assert!(!tv_scene.says("Directed by: Director 5"));
        assert!(tv_scene.outside().is_empty());

        // Coming soon date rule: day + full month without year unless > 11 months away; unreadable -> None.
        let today = (2026, 12, 29);
        assert_eq!(
            tv_surface.readable_coming_day_from("2027-01-14", today),
            Some((String::from("14 January"), false))
        );
        assert_eq!(
            tv_surface.readable_coming_day_from("2027-11-29", today),
            Some((String::from("29 November"), false))
        );
        assert_eq!(
            tv_surface.readable_coming_day_from("2027-11-30", today),
            Some((String::from("30 November 2027"), true))
        );
        assert_eq!(
            tv_surface.readable_coming_day_from("2028-01-14", today),
            Some((String::from("14 January 2028"), true))
        );
        assert_eq!(
            tv_surface.readable_coming_day_from("2027-13-01", today),
            None
        );
    }
}
