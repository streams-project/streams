//! A title's own page: its picture across the window, melting into the page, and everything there is
//! to say and do in one column under it. It has no bar over the picture, only the way back.
//!
//! The Mac's page (`MacTitle.swift`), number for number. The website opens a title as a pop-up
//! instead: the owner's choice, so do not bring the two together. It is laid out whole, as tall as what it holds, and scrolled by
//! moving all of it: the window is what cuts it off.

use contract::command::Command;
use contract::core_msg::Action;
use contract::screen::{Image, ImageRole, Season, Tile, TitleDetail};
use contract::{EpisodeRef, TitleKey, TitleKind};

use super::browse::length;
use super::letters::{lines_of, wide_of};
use super::peek::{self, GREY};
use super::scene::{Corner, Glyph, Ink, Part, Rect, Scene, ScrimDir, Stretch, Ticket, Touch};
use super::{Ask, LocalMove, Surface, report, sizes};

/// The column everything stands in, and the air under the last of it.
const COLUMN: f64 = 1080.0;
const FOOT: f64 = 56.0;
/// The most of the window the picture takes, and the least it is ever tall.
const ART_MOST: f64 = 0.74;
const ART_LEAST: f64 = 360.0;
/// The shade on the picture: how much of it the leading one and the lower one reach over.
const SHADE_BESIDE: (f64, f64) = (0.80, 0.72);
const SHADE_UNDER: f64 = 0.66;
/// Under the controls, which stand on the picture, and from the picture's foot to the facts.
const UNDER_CONTROLS: f64 = 22.0;
const TO_FACTS: f64 = 6.0;
/// The play button, each disc beside it, and what is between them.
const PLAY: f64 = 48.0;
const DISC: f64 = 44.0;
const BESIDE_PLAY: f64 = 12.0;
const BETWEEN: f64 = 8.0;
/// From the picture's foot to the flag across from them.
const FLAG_FOOT: f64 = 24.0;
/// The title's own lettering, or its name: the type, and its line.
const LETTERING: (f64, f64) = (420.0, 132.0);
const NAME: (f64, f64) = (56.0, 66.0);
const NAME_WIDE: f64 = 820.0;
const OVER_CONTROLS: f64 = 24.0;
/// From one section to the next, and a heading: its type and its box.
const SECTION: f64 = 44.0;
const HEADING: (f64, f64) = (24.0, 29.5);
/// A line of body text: its type and its box.
const BODY: (f64, f64) = (16.0, 26.0);
/// The facts: the share the story takes, and what is between it and the kinds.
const STORY: (f64, f64) = (0.64, 40.0);
/// An episode: the room its number takes, its picture, the air over and under it, and its words.
const NUMBER: f64 = 58.0;
const STILL: (f64, f64) = (176.0, 99.0);
const EPISODE_AIR: f64 = 18.0;
const WORDS: (f64, f64) = (20.0, 640.0);
/// The titles like this one: how many across, and what is between them.
const LIKE: (f64, f64) = (4.0, 16.0);

const ART: [ImageRole; 3] = [ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster];
const EPISODE_ART: [ImageRole; 3] = [ImageRole::Still, ImageRole::Backdrop, ImageRole::Poster];

/// The page of this title.
pub(super) fn address(title: TitleKey) -> String {
    format!(
        "{}{}-{}",
        contract::address::TITLE,
        title.kind().word(),
        title.id()
    )
}

/// Fingerprint of every input that can change a title page's laid-out height, so `travel` reuses
/// the height computed by `draw` without running `panel` a second time per scroll step.
fn travel_key(surface: &Surface, window: super::Window, detail: &TitleDetail) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut h = DefaultHasher::new();
    window.wide.to_bits().hash(&mut h);
    window.high.to_bits().hash(&mut h);
    surface.lang.hash(&mut h);
    surface.rtl.hash(&mut h);
    surface.words.len().hash(&mut h);
    detail.title.hash(&mut h);
    detail.overview.hash(&mut h);
    detail.genres.hash(&mut h);
    detail.cast.hash(&mut h);
    detail.made_by.hash(&mut h);
    detail.seasons.len().hash(&mut h);
    detail.more_like_this.len().hash(&mut h);
    let open_num = surface.season_open(detail);
    open_num.hash(&mut h);
    surface.detail_season_menu_open.hash(&mut h);
    if let Some(season) = surface
        .detail_season
        .as_ref()
        .filter(|s| s.number == open_num)
    {
        season.number.hash(&mut h);
        season.episodes.len().hash(&mut h);
        let still_px = window.picture_px(STILL.0);
        for ep in &season.episodes {
            ep.overview.hash(&mut h);
            super::browse::image_for_width(&ep.images, &EPISODE_ART, still_px)
                .is_some()
                .hash(&mut h);
        }
    }
    h.finish()
}

/// How far the panel can be scrolled in this window: all of it that does not fit.
pub(super) fn travel(surface: &Surface, window: super::Window) -> f64 {
    let Some(detail) = &surface.detail else {
        return 0.0;
    };
    let key = travel_key(surface, window, detail);
    if let Some((cached_key, cached_travel)) = surface.detail_travel_cache.get()
        && cached_key == key
    {
        return cached_travel;
    }
    // The same layout that draws it, so the two cannot disagree about how tall it is.
    let mut scratch = Scene::new(surface.face(), window);
    let travel = panel(surface, &mut scratch, detail).0;
    surface.detail_travel_cache.set(Some((key, travel)));
    travel
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene, detail: &TitleDetail) {
    // The ground under everything is already there, and does not move.
    let from = scene.parts.len();
    scene.arrives = Some(address(detail.title));
    let (travel, menu) = panel(surface, scene, detail);
    surface
        .detail_travel_cache
        .set(Some((travel_key(surface, scene.window, detail), travel)));
    let down = surface.detail_down.clamp(0.0, travel);
    for part in &mut scene.parts[from..] {
        part.rect.y -= down;
    }
    if let Some(thumb) = &mut scene.thumb {
        thumb.y -= down;
    }
    // The way back stays where it is, whatever runs under it.
    let y = (sizes::BAR_HIGH - DISC) / 2.0;
    let says = surface.text("common.back");
    let ask = Ask::Local(LocalMove::CloseTitle);
    let x = sizes::margin(scene.window.wide);
    disc(scene, x, y, Glyph::Back, says, ask);
    peek::rating(surface, scene, detail);
    if let Some(mut pick) = menu {
        pick.y -= down;
        season_menu(surface, scene, detail, pick);
    }
    report::draw(surface, scene, report::About::Title(detail.title));
}

/// The widest picture of the first of these roles that has one, and its role.
fn picture_with_role(images: &[Image], roles: &[ImageRole]) -> Option<(String, ImageRole)> {
    super::browse::image_with_role(images, roles)
}

fn picture(images: &[Image], roles: &[ImageRole]) -> Option<String> {
    picture_with_role(images, roles).map(|(url, _)| url)
}

#[cfg(test)]
std::thread_local! {
    static TITLE_LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Lay the page out from its top, and say how far it can be scrolled and where an open season
/// picker sits.
fn panel(surface: &Surface, scene: &mut Scene, detail: &TitleDetail) -> (f64, Option<Rect>) {
    #[cfg(test)]
    TITLE_LAYOUTS.with(|count| count.set(count.get() + 1));
    let window = scene.window;
    let column = COLUMN.min(sizes::content(window.wide));
    let inside = Rect::new((window.wide - column) / 2.0, 0.0, column, 0.0);
    let art = (window.wide * 9.0 / 16.0).min((window.high * ART_MOST).max(ART_LEAST));
    head(surface, scene, detail, art, inside);

    let mut y = art + TO_FACTS;
    y += facts(surface, scene, detail, inside, y);
    // An open menu hangs over what is under it, so it is drawn last in `draw`.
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
    let foot = menu.map_or(y, |pick| season_menu_bottom(detail, pick).max(y));
    ((foot + FOOT - window.high).max(0.0), menu)
}

/// The picture, the title's name on it and the one row of controls.
fn head(surface: &Surface, scene: &mut Scene, detail: &TitleDetail, art: f64, inside: Rect) {
    let wide = scene.window.wide;
    let all = Rect::new(0.0, 0.0, wide, art);
    if let Some((url, role)) = picture_with_role(&detail.images, &ART) {
        // Held by its top: faces are up there. Poster-only art fits whole (`contain`).
        scene.add(
            Part::picture(all, Corner::Square, url)
                .keeping(0.0)
                .fitted(role == ImageRole::Poster)
                .saying(detail.name.clone()),
        );
    }
    let (strength, reach) = SHADE_BESIDE;
    scene.add(Part::scrim(
        Rect::new(0.0, 0.0, wide * reach, art),
        Ink::Background,
        Corner::Square,
        ScrimDir::LeftToRight,
        strength,
        0.0,
    ));
    // It goes 1 px past the picture, so the last row of that is covered however the edge falls on
    // the screen's own pixels.
    let under = art * SHADE_UNDER;
    scene.add(Part::scrim(
        Rect::new(0.0, art - under, wide, under + 1.0),
        Ink::Background,
        Corner::Square,
        ScrimDir::BottomToTop,
        1.0,
        0.0,
    ));

    let controls = art - UNDER_CONTROLS - PLAY;
    let foot = controls - OVER_CONTROLS;
    if let Some(url) = picture(&detail.images, &[ImageRole::Logo]) {
        let (across, high) = LETTERING;
        let rect = Rect::new(inside.x, foot - high, across.min(inside.wide), high);
        scene.add(Part::lettering(rect, url, detail.name.clone()));
    } else {
        let size = (wide * 0.06).clamp(28.0, NAME.0);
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
    let controls = controls + (PLAY - DISC) / 2.0;
    let title = detail.title;
    let mut next = || {
        let rect = Rect::new(x, controls, DISC, DISC);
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
        let foot = art - FLAG_FOOT - DISC;
        disc(scene, inside.right() - DISC, foot, Glyph::Flag, says, ask);
    }
}

/// Play, or the reminder for a title that is not out yet. Gives back where it ends.
fn main_button(surface: &Surface, scene: &mut Scene, detail: &TitleDetail, x: f64, y: f64) -> f64 {
    let (size, weight) = (17.0, 600);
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
    // The hero's own button: 28 at each end, less the 4 a mark has round it inside its own box.
    let at = if coming.is_some() {
        28.0
    } else {
        24.0 + 24.0 + 8.0
    };
    let button = Rect::new(x, y, at + long + 28.0, PLAY);
    scene.add(
        Part::plate(button, Ink::Text, Corner::Button)
            .touched(Touch::Does(ask))
            .saying(word.clone()),
    );
    if coming.is_none() {
        scene.add(Part::glyph(
            Rect::new(x + 24.0, y + 12.0, 24.0, 24.0),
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
        self.counted("title.season", u32::try_from(many).unwrap_or(u32::MAX))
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
        scene.window.picture_px(STILL.0),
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
        name_wide -= wide + 20.0;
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

/// Where an open season menu ends vertically, so scroll travel stays tall enough to show it.
fn season_menu_bottom(detail: &TitleDetail, pick: Rect) -> f64 {
    let (row, pad) = (36.0, 5.0);
    pick.bottom() + 6.0 + 2.0 * pad + row * detail.seasons.len() as f64
}

/// Every season, under the box that opened the list. Traps keyboard focus and dismisses on an
/// outside press.
fn season_menu(surface: &Surface, scene: &mut Scene, detail: &TitleDetail, pick: Rect) {
    let (row, pad) = (36.0, 5.0);
    let wide = pick.wide.max(186.0);
    let menu = Rect::new(
        pick.right() - wide,
        pick.bottom() + 6.0,
        wide,
        2.0 * pad + row * detail.seasons.len() as f64,
    );
    let number = surface.season_open(detail);
    scene.trap_modal();
    let whole = Rect::new(0.0, 0.0, scene.window.wide, scene.window.high);
    scene.add(
        Part::plate(whole, Ink::Background, Corner::Square)
            .opacity(0.0)
            .touched(Touch::Does(Ask::Local(LocalMove::ToggleSeasonMenu)))
            .saying(surface.text("say.close")),
    );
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
        if let Some(pair) = super::browse::chosen_card(scene, rect, tile, Corner::Card, None) {
            scene.add(pair);
        } else if let Some((url, role)) = super::browse::image_for_width(
            &tile.images,
            &super::browse::TILE_ART,
            scene.window.picture_px(rect.wide),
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
    /// How long a title's page takes to fade in from the page's own ground.
    const ARRIVES_MS: u32 = 117;
    use crate::surfaces::reading::{flat, source};

    /// The web draws this page in a wide window, and its sheet states every number of it: each is
    /// written here from this file's own, so neither can move alone.
    #[test]
    fn the_mac_draws_the_same_title_page() {
        let mac = flat(&source("apps/apple/Sources/SurfacesMac/MacTitle.swift"));
        let painter = source("apps/desktop/src/main.rs");
        assert!(painter.contains(&format!(
            "arrivalSeconds = {}",
            f64::from(ARRIVES_MS) / 1000.0
        )));
        for says in [
            format!("min({COLUMN}, size.width - macPageMargin"),
            format!("min(size.width * 9 / 16, max({ART_LEAST}, size.height * {ART_MOST}))"),
            format!(
                "macEased(Back, from: {:.2}, to: {:.2})",
                SHADE_BESIDE.0, SHADE_BESIDE.1
            ),
            format!("macEased(Back, from: 1, to: {SHADE_UNDER:.2})"),
            format!("alignment: .leading, spacing: {OVER_CONTROLS}"),
            format!(
                "box: CGSize(width: {}, height: {}), fontSize: {}, line: {},",
                LETTERING.0, LETTERING.1, NAME.0, NAME.1
            ),
            format!(".frame(maxWidth: {NAME_WIDE}, alignment: .leading)"),
            format!(".padding(.bottom, {UNDER_CONTROLS})"),
            format!("alignment: .trailing).padding(.bottom, {FLAG_FOOT})"),
            format!("alignment: .leading, spacing: {SECTION}"),
            format!(".padding(.top, {TO_FACTS})"),
            format!(".padding(.bottom, {FOOT})"),
            format!("HStack(spacing: {BETWEEN})"),
            format!("size: {DISC})"),
            format!(".frame(height: {PLAY})"),
            format!(".padding(.trailing, {})", BESIDE_PLAY - BETWEEN),
            format!("let gap: CGFloat = {}", STORY.1),
            format!("(width - gap) * {}", STORY.0),
            format!(".line({}, 400, high: {})", BODY.0, BODY.1),
            format!(".brand({}, 500)", HEADING.0),
            format!(".frame(height: {})", HEADING.1),
            format!("CGSize(width: {}, height: {})", STILL.0, STILL.1),
            format!(".frame(width: {NUMBER})"),
            format!(".padding(.trailing, {})", WORDS.0),
            format!(".frame(maxWidth: {}, alignment: .leading)", WORDS.1),
            format!(".padding(.vertical, {EPISODE_AIR})"),
            format!("(CGFloat, CGFloat) = ({}, {})", LIKE.0, LIKE.1),
            format!(".linear(duration: {})", f64::from(ARRIVES_MS) / 1000.0),
        ] {
            assert!(mac.contains(&says), "the Mac's page does not say: {says}");
        }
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

    #[test]
    fn season_menu_traps_focus_and_dismisses_on_outside_click() {
        use contract::core_msg::Target;
        use contract::screen::{SeasonSummary, TitleDetail};
        use contract::{TitleKey, TitleKind};

        let book = super::super::reading::english();
        let window = super::super::Window::new(1440.0, 900.0);
        let mut surface = super::super::Surface::new();
        super::super::tests::route(&mut surface, Target::Title);
        surface.detail = Some(TitleDetail {
            title: TitleKey::new(TitleKind::Tv, 117).expect("valid tv key"),
            name: String::from("Breakwater"),
            year: Some(2025),
            overview: Some(String::from("An episodic thriller.")),
            age: None,
            genres: Vec::new(),
            cast: Vec::new(),
            made_by: Vec::new(),
            images: Vec::new(),
            seasons: vec![
                SeasonSummary {
                    number: 1,
                    episode_count: 6,
                },
                SeasonSummary {
                    number: 2,
                    episode_count: 8,
                },
            ],
            runtime_min: None,
            in_list: false,
            available_from: None,
            reminder_set: false,
            rating: None,
            resume: None,
            more_like_this: Vec::new(),
        });
        surface.detail_season_menu_open = true;
        surface.last_window.set(window);

        let scene = surface.draw(window);
        let reachable: Vec<&str> = scene
            .parts
            .iter()
            .filter(|p| p.reachable())
            .map(|p| p.says.as_str())
            .collect();
        assert!(
            !reachable.contains(&book["common.back"].as_str())
                && !reachable.contains(&book["common.play"].as_str()),
            "open season menu must trap focus away from title controls: {reachable:?}"
        );
        let before_scroll = surface.detail_down;
        let _ = surface.key("ArrowDown");
        assert_eq!(
            surface.detail_down, before_scroll,
            "ArrowDown inside open season menu must walk menu instead of scrolling page"
        );
        let _ = surface.click(window, 10.0, 10.0);
        assert!(
            !surface.detail_season_menu_open,
            "clicking outside must close the season menu"
        );
    }

    #[test]
    fn title_page_lays_out_once_per_scroll_step() {
        use contract::core_msg::Target;
        use contract::screen::{Episode, Season, SeasonSummary, TitleDetail};
        use contract::{TitleKey, TitleKind};

        let window = super::super::Window::new(1440.0, 900.0);
        let mut surface = super::super::Surface::new();
        super::super::tests::route(&mut surface, Target::Title);
        surface.detail = Some(TitleDetail {
            title: TitleKey::new(TitleKind::Tv, 117).expect("valid tv key"),
            name: String::from("Breakwater"),
            year: Some(2025),
            overview: Some(String::from("An episodic thriller.")),
            age: None,
            genres: vec![String::from("Drama")],
            cast: Vec::new(),
            made_by: Vec::new(),
            images: Vec::new(),
            seasons: vec![SeasonSummary {
                number: 1,
                episode_count: 20,
            }],
            runtime_min: None,
            in_list: false,
            available_from: None,
            reminder_set: false,
            rating: None,
            resume: None,
            more_like_this: Vec::new(),
        });
        surface.detail_season_num = Some(1);
        surface.detail_season = Some(Season {
            number: 1,
            name: None,
            episodes: (1..=20)
                .map(|n| Episode {
                    number: n,
                    name: format!("Episode {n}"),
                    overview: Some(String::from("A signal arrives from across the bay.")),
                    runtime_min: Some(45),
                    images: Vec::new(),
                    percent: None,
                })
                .collect(),
        });

        // Initial frame lays out the title page once.
        let _ = surface.draw(window);
        TITLE_LAYOUTS.with(|c| c.set(0));
        for _ in 0..5 {
            surface.wheel(window, 120.0);
            let _ = surface.draw(window);
        }
        let layouts = TITLE_LAYOUTS.with(|c| c.get());
        assert_eq!(
            layouts, 5,
            "5 scroll steps (wheel + draw) must lay out the title page once per step, got {layouts}"
        );
    }

    #[test]
    fn season_counts_follow_cldr_plurals_and_continue_percent_uses_arabic_digits() {
        use contract::core_msg::{RouteTarget, ScreenBody, Target, View};
        use contract::screen::{Screen, ScreenName, SeasonSummary, TitleDetail};
        use contract::{TitleKey, TitleKind};

        let ar_book: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&crate::surfaces::reading::source("strings/ar.json")).expect("ar");
        let en_book = crate::surfaces::reading::english();

        let mut surface = Surface::new();
        surface.lang = String::from("ar");
        surface.rtl = true;
        surface.digits = String::from("arab");
        surface.words = ar_book.clone();

        // Arabic CLDR plural categories: one / two / few (3..10) / many (11..99) / other (100).
        let strip_isolates = |s: String| s.replace(['\u{2068}', '\u{2069}'], "");
        assert_eq!(
            surface.seasons(1).map(&strip_isolates).as_deref(),
            Some("موسم واحد")
        );
        assert_eq!(
            surface.seasons(2).map(&strip_isolates).as_deref(),
            Some("موسمان")
        );
        assert_eq!(
            surface.seasons(4).map(&strip_isolates).as_deref(),
            Some("٤ مواسم")
        );
        assert_eq!(
            surface.seasons(11).map(&strip_isolates).as_deref(),
            Some("١١ موسمًا")
        );
        assert_eq!(
            surface.seasons(100).map(&strip_isolates).as_deref(),
            Some("١٠٠ موسم")
        );

        // Hero facts and Continue Watching bar on Arabic Browse.
        let hero_key = TitleKey::new(TitleKind::Tv, 7).expect("tv:7");
        surface.facts.insert(
            hero_key,
            TitleDetail {
                title: hero_key,
                name: String::from("Harbor"),
                year: Some(2026),
                overview: None,
                age: None,
                genres: vec![String::from("Drama")],
                cast: Vec::new(),
                made_by: Vec::new(),
                images: Vec::new(),
                seasons: vec![
                    SeasonSummary {
                        number: 1,
                        episode_count: 8,
                    },
                    SeasonSummary {
                        number: 2,
                        episode_count: 8,
                    },
                ],
                runtime_min: None,
                in_list: false,
                available_from: None,
                reminder_set: false,
                rating: None,
                resume: None,
                more_like_this: Vec::new(),
            },
        );
        let mut turn = crate::host::Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Home,
                screen: Some(ScreenName::Home),
                genre: None,
                title: None,
                episode: None,
                code: None,
                next: None,
            }),
            ..View::default()
        });
        turn.pages.push(ScreenBody {
            request: String::from("page"),
            body: crate::surfaces::reading::on_the_wire::<Screen>(
                r#"{"name":"home","ttl_s":60,"sections":[
                    {"id":"hero","kind":"hero","tiles":[{"title":"tv:7","name":"Harbor","images":[]}]},
                    {"id":"keep","kind":"continue","title":"Continue","tiles":[{"title":"movie:9","name":"Film","images":[],"percent":45}]}
                ]}"#,
            )
            .into(),
            stale: false,
        });
        surface.apply(&turn);
        let scene = surface.draw(super::super::Window::new(1440.0, 900.0));
        assert!(
            scene.says("موسمان"),
            "Arabic hero facts for 2 seasons must say موسمان, got {:?}",
            scene.words()
        );
        let watched = scene
            .parts
            .iter()
            .find(|p| p.says.contains('٪'))
            .map(|p| p.says.as_str())
            .unwrap_or("");
        assert!(
            watched.contains("٤٥") && !watched.contains("45"),
            "Arabic watched_percent must use Arabic-Indic digits: got {watched:?}"
        );

        // English stays completely unchanged ("1 Season", "2 Seasons").
        surface.lang = String::from("en");
        surface.rtl = false;
        surface.digits = String::from("latn");
        surface.words = en_book;
        assert_eq!(
            surface.seasons(1).map(&strip_isolates).as_deref(),
            Some("1 Season")
        );
        assert_eq!(
            surface.seasons(2).map(&strip_isolates).as_deref(),
            Some("2 Seasons")
        );
    }
}
