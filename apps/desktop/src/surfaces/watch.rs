//! The player screen: transport controls, age card, and `TimeWindow` skip marks.
//!
//! The core holds the play session and hands its active [`PlayView`] to the surface. As the player
//! advances, the shell reports the current position in milliseconds (`Surface::at`), and this
//! screen compares that position against `PlayView.windows` (`WindowKind::Intro`,
//! `WindowKind::Recap`, `WindowKind::Credits`, and `WindowKind::AgeCard`), matching the television
//! and web watch surfaces (`Moments.kt:33-34`, `Watch.kt:257-260,373-376,488-494`,
//! `Watch.swift:209-211,277,400-403`).

use std::time::{Duration, Instant};

use contract::address;
use contract::core_msg::{Action, PlayState, PlayView};
use contract::play::{Cue, TimeWindow, WindowKind};
use contract::screen::{AgeMark, AgeTone, ImageRole, TitleDetail};
use contract::{EpisodeRef, TitleKey};

use super::downloads::DownloadStatus;
use super::letters;
use super::report;
use super::scene::{Corner, Glyph, Ink, Part, Rect, Scene, ScrimDir, Ticket, Touch};
use super::{Ask, LocalMove, Surface, readable_language, sizes};

/// How long a paused title is left alone before its pause screen comes up: the web's
/// `PAUSE_SCREEN_IDLE_MS`.
const PAUSE_SCREEN_IDLE: Duration = Duration::from_millis(7500);

/// The page that names what is paused, once nobody has touched the window for a while.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PauseScreen {
    paused: bool,
    due: Option<Instant>,
    pub(super) up: bool,
}

impl PauseScreen {
    pub(super) const fn due(self) -> Option<Instant> {
        self.due
    }

    /// Start the wait when a title pauses, and drop everything when it plays on.
    pub(super) fn follow(&mut self, paused: bool, now: Instant) {
        if paused != self.paused {
            *self = Self {
                paused,
                due: paused.then(|| now + PAUSE_SCREEN_IDLE),
                up: false,
            };
        }
    }

    /// Someone touched the window. True when that took the screen down.
    pub(super) fn stir(&mut self, now: Instant) -> bool {
        let was_up = std::mem::take(&mut self.up);
        self.due = self.paused.then(|| now + PAUSE_SCREEN_IDLE);
        was_up
    }

    /// An open panel is being read: the wait starts again under it.
    pub(super) fn tick(&mut self, busy: bool, now: Instant) {
        if self.due.is_some_and(|at| at <= now) {
            self.up = !busy;
            self.due = busy.then(|| now + PAUSE_SCREEN_IDLE);
        }
    }
}

const RATE_STEPS: [(u32, &str); 6] = [
    (50, "0.5×"),
    (75, "0.75×"),
    (100, "1×"),
    (125, "1.25×"),
    (150, "1.5×"),
    (200, "2×"),
];

fn cinema_icon_button(
    scene: &mut Scene,
    rect: Rect,
    icon_size: f64,
    ink: Ink,
    glyph: Glyph,
    label: &str,
    ask: Ask,
) {
    scene.add(
        Part::plate(rect, Ink::Surface, Corner::Button)
            .opacity(0.01)
            .touched(Touch::Does(ask))
            .saying(label),
    );
    scene.add(Part::glyph(
        Rect::new(
            rect.x + (rect.wide - icon_size) / 2.0,
            rect.y + (rect.high - icon_size) / 2.0,
            icon_size,
            icon_size,
        ),
        ink,
        glyph,
    ));
}

fn watch_overlay_card(
    scene: &mut Scene,
    heading: &str,
    heading_size: f64,
    left_label: &str,
    left_ask: Ask,
    right_label: Option<(&str, Ask)>,
    below_label: Option<(&str, Ask)>,
) {
    scene.trap_modal();
    let wide = scene.window.wide;
    let high = scene.window.high;
    let pad = 28.0;
    let max_card_w = (wide - 48.0).clamp(240.0, 440.0);
    let inner_w = (max_card_w - pad * 2.0).max(160.0);
    let head_line = heading_size + 6.0;
    let head_lines = letters::lines_of(heading, heading_size, 700, inner_w, 4).max(1);
    let head_h = head_lines as f64 * head_line;
    let btn_h = 40.0;
    let left_w = (letters::wide_of(left_label, 14.0, 600) + 40.0).clamp(84.0, inner_w);
    let right_w = right_label.as_ref().map_or(0.0, |(label, _)| {
        (letters::wide_of(label, 14.0, 700) + 44.0).clamp(100.0, inner_w)
    });
    let gap = if right_label.is_some() { 12.0 } else { 0.0 };
    let btns_w = left_w + gap + right_w;
    let below_h = if below_label.is_some() { 28.0 } else { 0.0 };
    let below_gap = if below_label.is_some() { 16.0 } else { 0.0 };
    let below_w = below_label.as_ref().map_or(0.0, |(label, _)| {
        (letters::wide_of(label, 16.0, 400) + 16.0).min(inner_w)
    });
    let card_w = (btns_w
        .max(below_w)
        .max(letters::wide_of(heading, heading_size, 700).min(inner_w))
        + pad * 2.0)
        .clamp(240.0, max_card_w);
    let card_h = pad * 2.0 + head_h + 16.0 + btn_h + below_gap + below_h;
    let card = Rect::new(
        (wide - card_w) / 2.0,
        ((high - card_h) / 2.0).max(24.0),
        card_w,
        card_h,
    );
    scene.add(
        Part::plate(card, Ink::Surface, Corner::Panel)
            .opacity(0.94)
            .border(Ink::Text, 0.12, 1.0),
    );
    scene.add(
        Part::words(
            Rect::new(card.x + pad, card.y + pad, card.wide - pad * 2.0, head_h),
            Ink::Text,
            heading,
            heading_size,
            700,
        )
        .leading(head_line)
        .middle(),
    );
    let btn_y = card.y + pad + head_h + 16.0;
    let start_x = card.x + (card.wide - btns_w) / 2.0;
    let left_rect = Rect::new(start_x, btn_y, left_w, btn_h);
    scene.add(
        Part::plate(left_rect, Ink::Raised, Corner::Button)
            .touched(Touch::Does(left_ask))
            .saying(left_label),
    );
    scene.add(Part::words(left_rect, Ink::Text, left_label, 14.0, 600).middle());
    if let Some((right_text, right_ask)) = right_label {
        let right_rect = Rect::new(left_rect.right() + gap, btn_y, right_w, btn_h);
        scene.add(
            Part::plate(right_rect, Ink::Text, Corner::Button)
                .touched(Touch::Does(right_ask))
                .saying(right_text),
        );
        scene.add(Part::words(right_rect, Ink::Background, right_text, 14.0, 700).middle());
    }
    if let Some((below_text, below_ask)) = below_label {
        let below_rect = Rect::new(
            card.x + (card.wide - below_w) / 2.0,
            btn_y + btn_h + below_gap,
            below_w,
            below_h,
        );
        scene.add(
            Part::plate(below_rect, Ink::Surface, Corner::Field)
                .opacity(0.01)
                .touched(Touch::Does(below_ask))
                .saying(below_text),
        );
        scene.add(Part::words(below_rect, Ink::Muted, below_text, 16.0, 400).middle());
    }
}

/// Horizontal Speed dot-bar popover matching MacWatch (`390px` wide, 6 speed stops).
fn draw_speed_panel(surface: &Surface, scene: &mut Scene, anchor_right: f64, anchor_bottom: f64) {
    let wide = scene.window.wide;
    let margin = 28.0_f64.min(sizes::margin(wide));
    let panel_w = 390.0_f64.min((wide - margin * 2.0).max(240.0));
    let panel_h = 104.0;
    let panel_x = (anchor_right - panel_w).max(margin);
    let panel_y = (anchor_bottom - panel_h).max(margin + 48.0);
    let panel = Rect::new(panel_x, panel_y, panel_w, panel_h);
    scene.trap_modal();
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, wide, scene.window.high),
            Ink::Background,
            Corner::Square,
        )
        .opacity(0.0)
        .touched(Touch::Does(Ask::Local(LocalMove::ToggleSpeedPanel)))
        .saying(surface.text("say.close"))
        .keep_x(),
    );
    scene.add(
        Part::plate(panel, Ink::Surface, Corner::Panel)
            .opacity(0.95)
            .border(Ink::Text, 0.14, 1.0)
            .keep_x(),
    );
    scene.add(
        Part::words(
            Rect::new(panel.x + 22.0, panel.y + 16.0, panel.wide - 44.0, 20.0),
            Ink::Text,
            surface.text("player.speed"),
            15.0,
            700,
        )
        .keep_x(),
    );
    let current = surface
        .play
        .as_ref()
        .and_then(|p| p.rate_percent)
        .unwrap_or(100);
    let inner_x = panel.x + 22.0;
    let inner_w = panel.wide - 44.0;
    let step_w = inner_w / RATE_STEPS.len() as f64;
    let line_y = panel.y + 56.0;
    scene.add(
        Part::plate(
            Rect::new(
                inner_x + step_w / 2.0,
                line_y,
                (inner_w - step_w).max(0.0),
                2.0,
            ),
            Ink::Text,
            Corner::Square,
        )
        .opacity(0.22)
        .left_to_right(),
    );
    for (idx, (percent, label)) in RATE_STEPS.iter().enumerate() {
        let cx = inner_x + step_w * (idx as f64 + 0.5);
        let chosen = current == *percent;
        let text = surface.in_digits(label);
        let hit = Rect::new(inner_x + step_w * idx as f64, panel.y + 40.0, step_w, 52.0);
        scene.add(
            Part::plate(hit, Ink::Surface, Corner::Field)
                .opacity(0.01)
                .touched(Touch::Does(Ask::Act(Action::SetRate { percent: *percent })))
                .saying(text.clone())
                .left_to_right(),
        );
        if chosen {
            scene.add(
                Part::plate(
                    Rect::new(cx - 10.0, line_y - 9.0, 20.0, 20.0),
                    Ink::Accent,
                    Corner::ChipEnd,
                )
                .opacity(0.80)
                .left_to_right(),
            );
        }
        let dot = if chosen { 14.0 } else { 9.0 };
        scene.add(
            Part::plate(
                Rect::new(cx - dot / 2.0, line_y + 1.0 - dot / 2.0, dot, dot),
                if chosen { Ink::Text } else { Ink::Muted },
                Corner::ChipEnd,
            )
            .left_to_right(),
        );
        scene.add(
            Part::words(
                Rect::new(hit.x, panel.y + 72.0, hit.wide, 18.0),
                if chosen { Ink::Text } else { Ink::Muted },
                text,
                12.0,
                if chosen { 700 } else { 500 },
            )
            .middle()
            .left_to_right(),
        );
    }
}

/// Sleek cinema pill with a centered icon + label pair (zero lopsided trailing whitespace).
fn watch_icon_pill(
    scene: &mut Scene,
    rect: Rect,
    ink: Ink,
    on: Ink,
    glyph: Glyph,
    text: &str,
    ask: Ask,
) {
    watch_icon_pill_styled(scene, rect, ink, on, on, None, glyph, text, ask);
}

#[allow(clippy::too_many_arguments)]
fn watch_icon_pill_styled(
    scene: &mut Scene,
    rect: Rect,
    ink: Ink,
    glyph_on: Ink,
    text_on: Ink,
    border: Option<(Ink, f64, f64)>,
    glyph: Glyph,
    text: &str,
    ask: Ask,
) {
    let mut plate = Part::plate(rect, ink, Corner::Button)
        .touched(Touch::Does(ask))
        .saying(text);
    if let Some((b_ink, b_alpha, b_w)) = border {
        plate = plate.opacity(0.92).border(b_ink, b_alpha, b_w);
    } else if matches!(ink, Ink::Surface | Ink::Raised) {
        plate = plate.opacity(0.20);
    }
    scene.add(plate);
    let icon_s = 16.0;
    let gap = 8.0;
    let font_size = if scene.window.wide < 600.0 {
        12.5
    } else {
        14.0
    };
    let text_w = (text.chars().count() as f64) * 8.0;
    let group_w = (icon_s + gap + text_w).min((rect.wide - 20.0).max(icon_s));
    let start_x = rect.x + (rect.wide - group_w) / 2.0;
    scene.add(Part::glyph(
        Rect::new(start_x, rect.y + (rect.high - icon_s) / 2.0, icon_s, icon_s),
        glyph_on,
        glyph,
    ));
    scene.add(Part::words(
        Rect::new(
            start_x + icon_s + gap,
            rect.y,
            (rect.right() - (start_x + icon_s + gap) - 8.0).max(0.0),
            rect.high,
        ),
        text_on,
        text,
        font_size,
        600,
    ));
}

fn pill_width_for(wide: f64, text: &str, min_w: f64, max_w: f64) -> f64 {
    let per_char = if wide < 600.0 { 7.2 } else { 8.0 };
    let est = (text.chars().count() as f64) * per_char + 32.0;
    est.clamp(min_w, max_w)
}

/// What a skip control asks the shell to do when pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SkipTarget {
    /// Jump to the end of an intro or recap window (or its `seek_to_ms` target).
    Seek(u64),
    /// Open the next episode during closing credits.
    Next(String),
}

impl SkipTarget {
    #[must_use]
    pub(super) fn ask(&self) -> Ask {
        match self {
            Self::Seek(to_ms) => Ask::Act(Action::Seek { to_ms: *to_ms }),
            Self::Next(path) => Ask::Go(path.clone()),
        }
    }
}

/// The skip control offered at a moment of the film: its `strings/` key and target action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SkipOffer {
    pub label: &'static str,
    pub target: SkipTarget,
}

/// The first window of one of `kinds` that covers `at_ms`. Half-open (`start_ms..end_ms`),
/// matching `Moments.kt:33-34` and `Moments.swift:8-10`.
#[must_use]
pub(super) fn window_now<'a>(
    windows: &'a [TimeWindow],
    at_ms: u64,
    kinds: &[WindowKind],
) -> Option<&'a TimeWindow> {
    windows.iter().find(|window| {
        kinds.contains(&window.kind) && (window.start_ms..window.end_ms).contains(&at_ms)
    })
}

/// The watch address for an episode of a series, built from `contract::address::WATCH`.
#[must_use]
pub(super) fn watch_address(title: TitleKey, episode: &EpisodeRef) -> String {
    format!(
        "{}{}/{}/{}",
        address::WATCH,
        title.to_string().replace(':', "/"),
        episode.season,
        episode.episode
    )
}

/// The active skip offer for `play` at `at_ms`. Intro and recap windows seek to
/// `seek_to_ms.unwrap_or(end_ms)`; credits windows offer the next episode when one exists.
#[must_use]
pub(super) fn skip_offer(play: &PlayView, at_ms: u64) -> Option<SkipOffer> {
    if play.state == PlayState::Failed {
        return None;
    }
    if let Some(part) = window_now(
        &play.windows,
        at_ms,
        &[WindowKind::Intro, WindowKind::Recap],
    ) {
        let label = match part.kind {
            WindowKind::Intro => "player.skip_intro",
            _ => "player.skip_recap",
        };
        return Some(SkipOffer {
            label,
            target: SkipTarget::Seek(part.seek_to_ms.unwrap_or(part.end_ms)),
        });
    }
    let episode = play.next_episode.as_ref()?;
    window_now(&play.windows, at_ms, &[WindowKind::Credits]).map(|_| SkipOffer {
        label: "player.next",
        target: SkipTarget::Next(watch_address(play.title, episode)),
    })
}

fn active_cue_text(cues: &[Cue], time_ms: u64) -> Option<String> {
    let mut lines = Vec::new();
    for cue in cues {
        if cue.start_ms <= time_ms && time_ms < cue.end_ms && !cue.text.trim().is_empty() {
            lines.push(cue.text.trim());
        }
    }
    (!lines.is_empty()).then(|| lines.join(" — "))
}

fn format_clock(surface: &Surface, ms: u64) -> String {
    let secs = ms / 1000;
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
    let plain = if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    };
    surface.in_digits(&plain)
}

/// How wide a control pill in a corner of the player may be without colliding with its neighbour
/// across the window.
fn control_wide(wide: f64) -> f64 {
    ((sizes::content(wide) - sizes::GUTTER) / 2.0).clamp(0.0, sizes::READING / 2.0)
}

/// The maturity mark shown at the start of play (`WindowKind::AgeCard`).
///
/// Prefers the title's server-decided [`AgeMark`] so the tone is never re-ranked from the label
/// alone, and never borrows another title's rating. Falls back to the active age-card window's
/// label with [`AgeTone::Unknown`] before title details arrive.
fn watch_age_mark(
    playing: TitleKey,
    detail: Option<&TitleDetail>,
    window_label: Option<&str>,
) -> Option<AgeMark> {
    let label = window_label
        .map(str::trim)
        .filter(|text| !text.is_empty())?;
    if let Some(mark) = detail
        .filter(|d| d.title == playing)
        .and_then(|d| d.age.as_ref())
        .filter(|mark| !mark.label.trim().is_empty())
    {
        return Some(mark.clone());
    }
    Some(AgeMark {
        label: label.to_owned(),
        tone: AgeTone::Unknown,
    })
}

/// The age rating ticket shown once at the start of play (`WindowKind::AgeCard`).
fn age_card(scene: &mut Scene, wide: f64, mark: &AgeMark) {
    let edge = 28.0_f64.min(sizes::margin(wide));
    let top = sizes::BAR_HIGH + 16.0;
    let ticket = Ticket::new(mark, 16.0);
    let width = letters::wide_of_ticket(&ticket);
    let height = ticket.high();
    scene.add(Part::ticket(Rect::new(edge, top, width, height), ticket).saying(mark.label.clone()));
}

/// The "Are you still watching?" card shown when several episodes autoplayed untouched.
/// What is paused: "You're watching", its name, season and episode, and its story, with "Paused"
/// in the far corner. The web's `.watch-pause-screen`.
fn pause_screen(surface: &Surface, scene: &mut Scene, play: &PlayView) {
    const AWAY: f64 = 112.0;
    const APART: f64 = 10.0;
    let (wide, high) = (scene.window.wide, scene.window.high);
    scene.add(
        Part::plate(Rect::new(0.0, 0.0, wide, high), Ink::Black, Corner::Square).opacity(0.50),
    );
    let across = 560.0_f64.min(wide - AWAY * 2.0);
    let facts = surface.facts_of(play.title);
    // Each line: its words, size, weight, line height, how many lines at most, and its strength.
    let mut lines: Vec<(String, f64, u16, f64, usize, f64)> =
        vec![(surface.text("player.watching"), 14.0, 500, 17.0, 1, 0.70)];
    if let Some(facts) = facts {
        lines.push((facts.name.clone(), 44.0, 800, 48.4, 2, 1.0));
    }
    if let Some(episode) = &play.episode {
        for (key, n) in [
            ("title.season.number", episode.season),
            ("title.episode", episode.episode),
        ] {
            let said = surface
                .text(key)
                .replace("{n}", &surface.in_digits(&n.to_string()));
            lines.push((said, 18.0, 600, 22.0, 1, 0.88));
        }
    }
    if let Some(story) = facts.and_then(|facts| facts.overview.clone()) {
        lines.push((story, 15.0, 400, 22.0, 3, 0.75));
    }
    lines.retain(|line| !line.0.is_empty());
    let tall = |line: &(String, f64, u16, f64, usize, f64)| {
        letters::lines_of(&line.0, line.1, line.2, across, line.4) as f64 * line.3
    };
    let all: f64 = lines.iter().map(tall).sum::<f64>() + APART * (lines.len().max(1) - 1) as f64;
    let mut y = (high - all) / 2.0;
    for line in &lines {
        let line_high = tall(line);
        scene.add(
            Part::words(
                Rect::new(AWAY, y, across, line_high),
                Ink::Text,
                line.0.clone(),
                line.1,
                line.2,
            )
            .leading(line.3)
            .opacity(line.5),
        );
        y += line_high + APART;
    }
    scene.add(
        Part::words(
            Rect::new(wide - 44.0 - 200.0, high - 36.0 - 20.0, 200.0, 20.0),
            Ink::Text,
            surface.text("player.paused"),
            15.0,
            500,
        )
        .ending()
        .opacity(0.75),
    );
}

fn still_asking(surface: &Surface, scene: &mut Scene, play: &PlayView) {
    let yes_ask = match &play.next_episode {
        Some(episode) => Ask::Go(watch_address(play.title, episode)),
        None => Ask::Act(Action::Unpause),
    };
    watch_overlay_card(
        scene,
        &surface.text("player.still"),
        20.0,
        &surface.text("player.still.no"),
        Ask::Act(Action::Stop),
        Some((&surface.text("player.still.yes"), yes_ask)),
        None,
    );
}

/// Two-column dark-glass Audio & Subtitles overlay panel (`mac-watch-tracks-14langs.png`).
fn draw_tracks_panel(surface: &Surface, scene: &mut Scene, anchor_right: f64, anchor_bottom: f64) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);

    // Build Audio options. Always show the active default track when the driver has not reported
    // multiple streams yet so the left Audio column is never an empty void.
    let mut audio_rows: Vec<(String, bool, Ask)> = Vec::new();
    for track in surface.audio_tracks.iter().take(6) {
        let resolved = readable_language(
            track.lang.as_deref().unwrap_or(""),
            track.label.as_deref().unwrap_or(""),
        );
        let label = if resolved.is_empty() {
            track.id.clone()
        } else {
            resolved
        };
        audio_rows.push((
            label,
            track.selected,
            Ask::Act(Action::SelectAudio {
                track: track.id.clone(),
            }),
        ));
    }
    if audio_rows.is_empty() {
        let fallback_lang = readable_language(surface.lang(), &surface.text("language.name"));
        let label = if fallback_lang.is_empty() {
            surface.text("player.audio")
        } else {
            fallback_lang
        };
        audio_rows.push((label, true, Ask::Local(LocalMove::Noop)));
    }

    // Build Subtitle options (Off + sidecar languages + embedded text tracks).
    let active_sidecar = surface
        .play
        .as_ref()
        .and_then(|play| play.active_subtitle_file.as_deref());
    let any_sub_selected =
        active_sidecar.is_some() || surface.text_tracks.iter().any(|t| t.selected);
    let mut sub_rows: Vec<(String, bool, Ask)> = vec![(
        surface.text("player.subtitles_off"),
        !any_sub_selected,
        Ask::Act(Action::SelectText { track: None }),
    )];
    if let Some(subtitles) = surface
        .play
        .as_ref()
        .and_then(|play| play.subtitles.as_ref())
    {
        for lang in subtitles.languages.iter().take(6) {
            if let Some(first) = lang.files.first() {
                let is_active =
                    active_sidecar.is_some_and(|act| lang.files.iter().any(|f| f.id == act));
                let target_id = active_sidecar
                    .filter(|act| lang.files.iter().any(|f| f.id == *act))
                    .unwrap_or(first.id.as_str())
                    .to_owned();
                let label = readable_language(&lang.lang, &lang.label);
                sub_rows.push((
                    label,
                    is_active,
                    Ask::Act(Action::SelectText {
                        track: Some(target_id),
                    }),
                ));
            }
        }
    }
    for track in surface.text_tracks.iter().take(4) {
        let resolved = readable_language(
            track.lang.as_deref().unwrap_or(""),
            track.label.as_deref().unwrap_or(""),
        );
        let label = if resolved.is_empty() {
            track.id.clone()
        } else {
            resolved
        };
        let is_active = active_sidecar.is_none() && track.selected;
        sub_rows.push((
            label,
            is_active,
            Ask::Act(Action::SelectText {
                track: Some(track.id.clone()),
            }),
        ));
    }

    let has_audio = !audio_rows.is_empty();
    let two_col = wide >= 560.0;
    let col_w = if two_col { 204.0 } else { 236.0 };
    let pad = 16.0_f64;
    let col_gap = 16.0;
    let panel_w = if two_col {
        pad * 2.0 + col_w * 2.0 + col_gap
    } else {
        (pad * 2.0 + col_w).min(sizes::content(wide))
    };
    let row_h = 38.0;
    let row_gap = 4.0;
    let max_rows = if two_col {
        audio_rows.len().max(sub_rows.len())
    } else {
        audio_rows.len() + sub_rows.len() + usize::from(has_audio)
    };
    let panel_h = (pad * 2.0 + 28.0 + (max_rows as f64) * (row_h + row_gap) + 4.0)
        .min((anchor_bottom - margin - 52.0).max(120.0));
    let panel_x = (anchor_right - panel_w).max(margin);
    let panel_y = (anchor_bottom - panel_h).max(margin + 48.0);
    let panel = Rect::new(panel_x, panel_y, panel_w, panel_h);

    scene.trap_modal();
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, wide, scene.window.high),
            Ink::Background,
            Corner::Square,
        )
        .opacity(0.0)
        .touched(Touch::Does(Ask::Local(LocalMove::ToggleTracksPanel)))
        .saying(surface.text("say.close"))
        .keep_x(),
    );
    let from = scene.parts.len();
    scene.add(
        Part::plate(panel, Ink::Surface, Corner::Card)
            .opacity(0.95)
            .border(Ink::Text, 0.14, 1.0),
    );

    let draw_column = |scene: &mut Scene,
                       x: f64,
                       mut y: f64,
                       w: f64,
                       heading: &str,
                       rows: &[(String, bool, Ask)],
                       limit_y: f64| {
        scene.add(Part::words(
            Rect::new(x + 8.0, y, w - 16.0, 20.0),
            Ink::Muted,
            heading,
            12.5,
            600,
        ));
        y += 28.0;
        for (label, selected, ask) in rows {
            if y + row_h > limit_y {
                break;
            }
            let r = Rect::new(x, y, w, row_h);
            let mut plate = Part::plate(
                r,
                if *selected { Ink::Raised } else { Ink::Surface },
                Corner::Field,
            )
            .opacity(if *selected { 0.92 } else { 0.01 })
            .touched(Touch::Does(ask.clone()))
            .saying(label.clone());
            if *selected {
                plate = plate.border(Ink::Text, 0.12, 1.0);
            }
            scene.add(plate);
            scene.add(Part::words(
                Rect::new(r.x + 12.0, r.y, (r.wide - 38.0).max(24.0), r.high),
                Ink::Text,
                label.clone(),
                14.0,
                if *selected { 600 } else { 400 },
            ));
            if *selected {
                scene.add(Part::glyph(
                    Rect::new(r.right() - 26.0, r.y + (r.high - 15.0) / 2.0, 15.0, 15.0),
                    Ink::Accent,
                    Glyph::Check,
                ));
            }
            y += row_h + row_gap;
        }
    };

    let limit_y = panel.bottom() - 8.0;
    if two_col {
        draw_column(
            scene,
            panel.x + pad,
            panel.y + pad,
            col_w,
            &surface.text("player.audio"),
            &audio_rows,
            limit_y,
        );
        scene.add(
            Part::plate(
                Rect::new(
                    panel.x + pad + col_w + col_gap / 2.0,
                    panel.y + pad,
                    1.0,
                    panel.high - pad * 2.0,
                ),
                Ink::Text,
                Corner::Square,
            )
            .opacity(0.10),
        );
        draw_column(
            scene,
            panel.x + pad + col_w + col_gap,
            panel.y + pad,
            col_w,
            &surface.text("player.subtitles"),
            &sub_rows,
            limit_y,
        );
    } else {
        draw_column(
            scene,
            panel.x + pad,
            panel.y + pad,
            panel.wide - pad * 2.0,
            &surface.text("player.subtitles"),
            &sub_rows,
            limit_y,
        );
    }
    // Keep the panel anchored over the Subtitles button while its columns and rows read RTL.
    for part in &mut scene.parts[from..] {
        if surface.rtl {
            part.rect.x = panel.x + panel.right() - part.rect.right();
        }
        part.keep_x = true;
    }
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let high = scene.window.high;
    let edge = 28.0_f64.min(sizes::margin(wide));
    let compact = wide < 940.0;
    let button_wide = control_wide(wide);

    // Pure black stage behind the player.
    let all = Rect::new(0.0, 0.0, wide, high);
    scene.add(Part::plate(all, Ink::Black, Corner::Square));

    let failed = surface
        .play
        .as_ref()
        .is_some_and(|play| play.state == PlayState::Failed);
    if failed {
        // The reason the server gave, by its words or its label, and the plain sentence without one.
        let said = surface
            .notice
            .as_ref()
            .map(|notice| {
                if notice.text.is_empty() {
                    surface.text(&notice.label)
                } else {
                    notice.text.clone()
                }
            })
            .filter(|said| !said.is_empty())
            .unwrap_or_else(|| surface.text("error.no_source"));
        let retry_label = surface.text("problem.retry");
        let retry = surface.play.as_ref().map(|play| {
            (
                retry_label.as_str(),
                Ask::Act(Action::Play {
                    title: play.title,
                    episode: play.episode.clone(),
                }),
            )
        });
        let report_label = surface.text("report.problem");
        let report_below = surface.may_report().then_some((
            report_label.as_str(),
            Ask::Local(LocalMove::Report(report::ReportMove::Open(
                report::About::Play,
            ))),
        ));
        watch_overlay_card(
            scene,
            &said,
            18.0,
            &surface.text("player.back"),
            Ask::Act(Action::Stop),
            retry,
            report_below,
        );
        report::draw(surface, scene, report::About::Play);
        return;
    }

    if let Some(play) = &surface.play
        && play.still_asking
    {
        still_asking(surface, scene, play);
        return;
    }

    // The picture plays in the player's own window. Behind these controls is what is playing, so
    // the window that holds them is not an empty one.
    if let Some((still_url, _)) = surface
        .play
        .as_ref()
        .and_then(|play| surface.facts_of(play.title))
        .and_then(|facts| {
            super::browse::image_with_role(
                &facts.images,
                &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Art],
            )
        })
    {
        scene.add(Part::picture(all, Corner::Square, still_url));
        scene.add(Part::plate(all, Ink::Black, Corner::Square).opacity(0.18));
    }

    if surface.pause.up
        && let Some(play) = &surface.play
    {
        pause_screen(surface, scene, play);
        return;
    }

    // Top and bottom cinema vignette gradients so controls read crisply over any video frame.
    scene.add(Part::scrim(
        Rect::new(0.0, 0.0, wide, 112.0_f64.min(high * 0.28)),
        Ink::Black,
        Corner::Square,
        ScrimDir::TopToBottom,
        0.72,
        0.0,
    ));
    let bottom_scrim_h = 180.0_f64.min(high * 0.42);
    scene.add(Part::scrim(
        Rect::new(0.0, (high - bottom_scrim_h).max(0.0), wide, bottom_scrim_h),
        Ink::Black,
        Corner::Square,
        ScrimDir::BottomToTop,
        0.90,
        0.0,
    ));

    // Top-left 40x40 Back icon button (matching MacWatch & Web).
    let top_y = 20.0;
    let back_rect = Rect::new(edge, top_y, 40.0, 40.0);
    scene.add(
        Part::plate(back_rect, Ink::Raised, Corner::Button)
            .opacity(0.32)
            .border(Ink::Text, 0.14, 1.0)
            .touched(Touch::Does(Ask::Act(Action::Stop)))
            .saying(surface.text("player.back")),
    );
    scene.add(Part::glyph(
        Rect::new(back_rect.x + 11.0, back_rect.y + 11.0, 18.0, 18.0),
        Ink::Text,
        Glyph::Back,
    ));

    let is_live = surface.is_live_stream();
    let pill = 40.0_f64;
    let mut top_right = wide - edge;

    // Top-right Report a problem flag (matching Netflix & Web player `control-flag`).
    if surface.may_report() {
        let fx = (top_right - 40.0).max(back_rect.right() + 12.0);
        if fx + 40.0 <= top_right + 0.01 {
            cinema_icon_button(
                scene,
                Rect::new(fx, top_y, 40.0, 40.0),
                20.0,
                Ink::Text,
                Glyph::Flag,
                &surface.text("report.problem"),
                Ask::Local(LocalMove::Report(report::ReportMove::Open(
                    report::About::Play,
                ))),
            );
            top_right = fx - 12.0;
        }
    }

    // Top-right offline download pill (VOD + grant-capable + signed-in).
    if !is_live
        && let Some(play) = &surface.play
        && play.download_play_id.is_some()
        && play.attempt.is_some()
        && surface.active_download_scope().is_some()
    {
        let already_saved = surface.is_downloaded(play.title, play.episode.as_ref());
        let (dl_label, dl_glyph, dl_ink, dl_on, dl_ask) =
            if already_saved || surface.download_status == DownloadStatus::Downloaded {
                (
                    surface.text("player.downloaded"),
                    Glyph::Check,
                    Ink::Accent,
                    Ink::AccentText,
                    Ask::Local(LocalMove::OpenDownloads),
                )
            } else if surface.download_status == DownloadStatus::Downloading {
                (
                    surface.text("player.downloading"),
                    Glyph::Download,
                    Ink::Raised,
                    Ink::Muted,
                    Ask::Local(LocalMove::Noop),
                )
            } else {
                (
                    surface.text("player.download"),
                    Glyph::Download,
                    Ink::Surface,
                    Ink::Text,
                    Ask::Local(LocalMove::RequestDownload),
                )
            };
        let dl_w = pill_width_for(wide, &dl_label, 124.0, 190.0);
        let dl_x = (top_right - dl_w).max(back_rect.right() + 16.0);
        if dl_x + dl_w <= top_right + 0.01 {
            watch_icon_pill(
                scene,
                Rect::new(dl_x, top_y, dl_w, pill),
                dl_ink,
                dl_on,
                dl_glyph,
                &dl_label,
                dl_ask,
            );
        }
    }

    let row_h = 44.0_f64;
    let bottom_y = (high - 18.0 - row_h).max(top_y + pill + 16.0);
    let playing = surface.play.as_ref().is_some_and(|play| {
        !matches!(
            play.state,
            PlayState::Paused | PlayState::Ended | PlayState::Failed
        )
    });
    let transport_word = surface.text(if playing { "say.pause" } else { "common.play" });
    let transport_ask = Ask::Act(if playing {
        Action::Pause
    } else {
        Action::Unpause
    });

    // Cinema scrubber: 3px track (Accent fill + 14px Accent knob) + remaining time on right.
    // Film time runs left to right in every language.
    let scrubber_y = (bottom_y - 22.0).max(top_y + pill + 12.0);
    if !is_live && (surface.duration_ms > 0 || surface.position_ms > 0) {
        let remaining_ms = if surface.duration_ms > 0 {
            surface.duration_ms.saturating_sub(surface.position_ms)
        } else {
            surface.position_ms
        };
        let rem_str = format_clock(surface, remaining_ms);
        let right_w = (letters::wide_of(&rem_str, 13.0, 500) + 6.0).max(40.0);
        scene.add(
            Part::words(
                Rect::new(wide - edge - right_w, scrubber_y - 8.0, right_w, 20.0),
                Ink::Text,
                rem_str,
                13.0,
                500,
            )
            .opacity(0.88)
            .ending()
            .left_to_right(),
        );
        let track_x = edge;
        let track_w = (wide - edge - right_w - 14.0 - track_x).max(40.0);
        let track = Rect::new(track_x, scrubber_y, track_w, 3.0);
        scene.add(
            Part::plate(track, Ink::Text, Corner::ChipEnd)
                .opacity(0.32)
                .left_to_right(),
        );
        if surface.duration_ms > 0 {
            let frac = (surface.position_ms as f64 / surface.duration_ms as f64).clamp(0.0, 1.0);
            let filled_w = (track_w * frac).max(0.0);
            if filled_w > 0.0 {
                scene.add(
                    Part::plate(
                        Rect::new(track.x, track.y, filled_w, track.high),
                        Ink::Accent,
                        Corner::ChipEnd,
                    )
                    .left_to_right(),
                );
            }
            let knob_x = (track.x + filled_w - 7.0).clamp(track.x, track.right() - 14.0);
            scene.add(
                Part::plate(
                    Rect::new(knob_x, track.y - 5.5, 14.0, 14.0),
                    Ink::Accent,
                    Corner::ChipEnd,
                )
                .left_to_right(),
            );
            let at_str = format_clock(surface, surface.position_ms);
            let len_str = format_clock(surface, surface.duration_ms);
            let pos_label = surface
                .text("say.position")
                .replace("{at}", &at_str)
                .replace("{length}", &len_str);
            scene.add(
                Part::plate(
                    Rect::new(track.x, scrubber_y - 9.0, track.wide, 22.0),
                    Ink::Surface,
                    Corner::ChipEnd,
                )
                .opacity(0.0)
                .touched(Touch::Scrub)
                .saying(pos_label)
                .left_to_right(),
            );
        }
    }

    // Bottom-left borderless cinema transport cluster (Play/Pause, Back 10, Forward 10, Restart).
    let transport_from = scene.parts.len();
    let icon_gap = if compact { 10.0 } else { 16.0 };
    let icon_y = bottom_y + (row_h - 36.0) / 2.0;
    let mut bx = edge;

    cinema_icon_button(
        scene,
        Rect::new(bx, icon_y, 36.0, 36.0),
        26.0,
        Ink::Text,
        if playing { Glyph::Pause } else { Glyph::Play },
        &transport_word,
        transport_ask,
    );
    bx += 36.0 + icon_gap;

    if is_live {
        let live_word = surface.text("player.live");
        let live_w = (letters::wide_of(&live_word, 12.5, 700) + 39.0).max(70.0);
        let live_rect = Rect::new(bx, bottom_y + 7.0, live_w, 30.0);
        scene.add(
            Part::plate(live_rect, Ink::Join, Corner::Chip)
                .opacity(0.24)
                .border(Ink::Join, 0.85, 1.2)
                .saying(live_word.clone()),
        );
        scene.add(Part::glyph(
            Rect::new(live_rect.x + 12.0, live_rect.y + 10.0, 10.0, 10.0),
            Ink::Join,
            Glyph::LiveDot,
        ));
        scene.add(Part::words(
            Rect::new(live_rect.x + 27.0, live_rect.y, live_w - 31.0, 30.0),
            Ink::Text,
            live_word,
            12.5,
            700,
        ));
        bx += live_w + icon_gap;
    } else {
        cinema_icon_button(
            scene,
            Rect::new(bx, icon_y, 36.0, 36.0),
            24.0,
            Ink::Text,
            Glyph::Back10,
            &surface.text("player.back_10"),
            Ask::Act(Action::Seek {
                to_ms: surface.position_ms.saturating_sub(10_000),
            }),
        );
        bx += 36.0 + icon_gap;

        let fwd_target = {
            let next = surface.position_ms.saturating_add(10_000);
            if surface.duration_ms > 0 {
                next.min(surface.duration_ms)
            } else {
                next
            }
        };
        cinema_icon_button(
            scene,
            Rect::new(bx, icon_y, 36.0, 36.0),
            24.0,
            Ink::Text,
            Glyph::Forward10,
            &surface.text("player.forward_10"),
            Ask::Act(Action::Seek { to_ms: fwd_target }),
        );
        bx += 36.0 + icon_gap;

        if surface.position_ms > 5_000 && bx + 36.0 < wide * 0.45 {
            cinema_icon_button(
                scene,
                Rect::new(bx, icon_y, 36.0, 36.0),
                20.0,
                Ink::Text,
                Glyph::Refresh,
                &surface.text("player.restart"),
                Ask::Act(Action::Seek { to_ms: 0 }),
            );
            bx += 36.0 + icon_gap;
        }
    }

    // Volume mute toggle + horizontal slider matching Web (`72px`) & MacWatch.
    let heard = surface.heard();
    let vol_label = surface.text(if heard == 0 {
        "player.unmute"
    } else {
        "player.audio"
    });
    cinema_icon_button(
        scene,
        Rect::new(bx, icon_y, 36.0, 36.0),
        22.0,
        Ink::Text,
        if heard == 0 {
            Glyph::Muted
        } else {
            Glyph::Speaker
        },
        &vol_label,
        Ask::Local(LocalMove::Mute),
    );
    bx += 36.0;
    if !compact && bx + 6.0 + 72.0 < wide * 0.48 {
        let slider_x = bx + 6.0;
        let slider_w = 72.0;
        let track_y = icon_y + (36.0 - 4.0) / 2.0;
        let track = Rect::new(slider_x, track_y, slider_w, 4.0);
        scene.add(Part::plate(track, Ink::Text, Corner::ChipEnd).opacity(0.30));
        let fill_w = slider_w * (f64::from(heard) / 100.0);
        if fill_w > 0.0 {
            scene.add(Part::plate(
                Rect::new(slider_x, track_y, fill_w, 4.0),
                Ink::Text,
                Corner::ChipEnd,
            ));
        }
        let thumb_x = (slider_x + fill_w - 6.0).clamp(slider_x, slider_x + slider_w - 12.0);
        scene.add(Part::plate(
            Rect::new(thumb_x, icon_y + (36.0 - 12.0) / 2.0, 12.0, 12.0),
            Ink::Text,
            Corner::ChipEnd,
        ));
        // Five clickable zones along the bar so mouse clicks adjust volume cleanly.
        let steps: [u8; 5] = [20, 40, 60, 80, 100];
        let seg_w = slider_w / steps.len() as f64;
        for (idx, level) in steps.iter().enumerate() {
            let hit = Rect::new(slider_x + seg_w * idx as f64, icon_y, seg_w, 36.0);
            let digits = surface.in_digits(&level.to_string());
            scene.add(
                Part::plate(hit, Ink::Surface, Corner::Square)
                    .opacity(0.01)
                    .touched(Touch::Does(Ask::Local(LocalMove::SoundAt(*level))))
                    .saying(format!("{} {digits}%", surface.text("player.audio"))),
            );
        }
        bx = slider_x + slider_w + icon_gap;
    } else {
        bx += icon_gap;
    }

    // Bottom-right borderless cinema cluster: Next, Speed, Audio & Subtitles, Next Subtitle, Fullscreen.
    let mut right_edge = wide - edge;

    let has_tracks = surface
        .play
        .as_ref()
        .and_then(|p| p.subtitles.as_ref())
        .is_some_and(|s| !s.languages.is_empty())
        || !surface.text_tracks.is_empty()
        || surface.audio_tracks.len() > 1;

    let active_sidecar = surface
        .play
        .as_ref()
        .and_then(|play| play.active_subtitle_file.as_deref());
    let has_multiple_sidecars = surface
        .play
        .as_ref()
        .and_then(|play| play.subtitles.as_ref())
        .is_some_and(|subtitles| {
            active_sidecar.is_some_and(|active| {
                subtitles
                    .languages
                    .iter()
                    .any(|lang| lang.files.len() > 1 && lang.files.iter().any(|f| f.id == active))
            })
        });

    if has_multiple_sidecars && right_edge - 36.0 >= bx + 12.0 {
        let nx = right_edge - 36.0;
        cinema_icon_button(
            scene,
            Rect::new(nx, icon_y, 36.0, 36.0),
            20.0,
            Ink::Text,
            Glyph::Refresh,
            &surface.text("player.next_subtitle"),
            Ask::Act(Action::NextSubtitleFile),
        );
        right_edge = nx - icon_gap;
    }

    if has_tracks && right_edge - 36.0 >= bx + 12.0 {
        let sx = right_edge - 36.0;
        let sub_label = surface.text("player.audio_subtitles");
        cinema_icon_button(
            scene,
            Rect::new(sx, icon_y, 36.0, 36.0),
            23.0,
            if surface.tracks_panel_open {
                Ink::Accent
            } else {
                Ink::Text
            },
            Glyph::Subtitles,
            &sub_label,
            Ask::Local(LocalMove::ToggleTracksPanel),
        );
        right_edge = sx - icon_gap;
    }

    if !is_live {
        let current_rate = surface
            .play
            .as_ref()
            .and_then(|play| play.rate_percent)
            .unwrap_or(100);
        let rate_plain = RATE_STEPS
            .iter()
            .find(|(p, _)| *p == current_rate)
            .map_or("1×", |(_, label)| *label);
        let rate_label = surface.in_digits(rate_plain);
        let show_badge = current_rate != 100;
        let speed_w = if show_badge {
            (36.0 + letters::wide_of(&rate_label, 13.0, 700) + 6.0).min(88.0)
        } else {
            36.0
        };
        if right_edge - speed_w >= bx + 12.0 {
            let rx = right_edge - speed_w;
            let hit = Rect::new(rx, icon_y, speed_w, 36.0);
            scene.add(
                Part::plate(hit, Ink::Surface, Corner::Button)
                    .opacity(0.01)
                    .touched(Touch::Does(Ask::Local(LocalMove::ToggleSpeedPanel)))
                    .saying(surface.text("player.speed")),
            );
            scene.add(Part::glyph(
                Rect::new(rx + 8.0, icon_y + 8.0, 20.0, 20.0),
                if surface.speed_panel_open {
                    Ink::Accent
                } else {
                    Ink::Text
                },
                Glyph::Speed,
            ));
            if show_badge {
                scene.add(Part::words(
                    Rect::new(rx + 32.0, icon_y, speed_w - 32.0, 36.0),
                    Ink::Text,
                    rate_label,
                    13.0,
                    700,
                ));
            }
            right_edge = rx - icon_gap;
        }
    }

    // Next Episode icon button on transport bar (matching Web, MacWatch, and Netflix).
    if let Some(play) = &surface.play
        && let Some(next_ep) = &play.next_episode
        && right_edge - 36.0 >= bx + 12.0
    {
        let nx = right_edge - 36.0;
        cinema_icon_button(
            scene,
            Rect::new(nx, icon_y, 36.0, 36.0),
            22.0,
            Ink::Text,
            Glyph::Next,
            &surface.text("player.next"),
            Ask::Go(watch_address(play.title, next_ep)),
        );
        right_edge = nx - icon_gap;
    }

    // Transport controls and volume stay left to right in every language.
    for part in &mut scene.parts[transport_from..] {
        part.keep_x = true;
        part.ltr = true;
    }

    // Centered Title + Episode on the transport row (matching MacWatch & Netflix).
    if let Some(play) = &surface.play {
        let mut center_parts = Vec::new();
        if let Some(detail) = surface.facts_of(play.title)
            && !detail.name.is_empty()
        {
            center_parts.push(detail.name.clone());
        }
        if let Some(ep) = &play.episode {
            center_parts.push(format!(
                "S{} E{}",
                surface.in_digits(&ep.season.to_string()),
                surface.in_digits(&ep.episode.to_string())
            ));
        }
        let avail_w = right_edge - bx - 16.0;
        if !center_parts.is_empty() && avail_w >= 80.0 {
            let label = center_parts.join("  ");
            scene.add(
                Part::words(
                    Rect::new(bx + 8.0, bottom_y, avail_w, row_h),
                    Ink::Text,
                    label,
                    15.0,
                    700,
                )
                .middle()
                .keep_x(),
            );
        }
    }

    // Active sidecar subtitle cue overlay centered cleanly above the scrubber bar.
    if !surface.tracks_panel_open
        && !surface.speed_panel_open
        && let Some(cue_text) = active_cue_text(&surface.sidecar_cues, surface.position_ms)
    {
        let (cue_size, cue_line) = sizes::body_type(wide);
        let cue_wide = sizes::content(wide).min(sizes::READING);
        let cue_high = cue_line + 14.0;
        let cue_y = (scrubber_y - cue_high - 28.0).max(top_y + pill + 16.0);
        let cue_rect = Rect::new(
            ((wide - cue_wide) / 2.0).max(edge),
            cue_y,
            cue_wide,
            cue_high,
        );
        scene.add(Part::plate(cue_rect, Ink::Background, Corner::Field).opacity(0.68));
        scene.add(
            Part::words(
                Rect::new(
                    cue_rect.x + 14.0,
                    cue_rect.y,
                    (cue_rect.wide - 28.0).max(0.0),
                    cue_rect.high,
                ),
                Ink::Text,
                cue_text,
                cue_size.min(20.0),
                600,
            )
            .middle(),
        );
    }

    // Popover panels above bottom-right of transport bar.
    if !is_live && surface.speed_panel_open {
        draw_speed_panel(surface, scene, wide - edge, scrubber_y - 16.0);
        return;
    }
    if has_tracks && surface.tracks_panel_open {
        draw_tracks_panel(surface, scene, wide - edge, scrubber_y - 16.0);
        return;
    }

    let Some(play) = &surface.play else {
        return;
    };

    if let Some(mark) = watch_age_mark(
        play.title,
        surface.facts_of(play.title),
        window_now(&play.windows, surface.position_ms, &[WindowKind::AgeCard])
            .and_then(|window| window.text.as_deref()),
    ) {
        age_card(scene, wide, &mark);
    }

    if !is_live && let Some(offer) = skip_offer(play, surface.position_ms) {
        let words = surface.text(offer.label);
        if !words.is_empty() {
            let skip_w = (letters::wide_of(&words, 14.0, 700) + 40.0).clamp(112.0, button_wide);
            let skip_x = (wide - edge - skip_w).max(edge);
            let skip_y = (scrubber_y - pill - 20.0).max(top_y + pill + 16.0);
            let skip_rect = Rect::new(skip_x, skip_y, skip_w, pill);
            scene.add(
                Part::plate(skip_rect, Ink::Text, Corner::Button)
                    .touched(Touch::Does(offer.target.ask()))
                    .saying(words.clone()),
            );
            scene.add(Part::words(skip_rect, Ink::Background, words, 14.0, 700).middle());
        }
    }

    report::draw(surface, scene, report::About::Play);
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{Action, PlayState, PlayView, Target, View};
    use contract::play::{TimeWindow, WindowKind};
    use contract::{EpisodeRef, TitleKey, TitleKind};

    use std::time::{Duration, Instant};

    use super::super::reading::english;
    use super::super::scene::{Ink, Mark};
    use super::super::tests::route;
    use super::super::{Ask, Face, Surface, Window};
    use super::{PAUSE_SCREEN_IDLE, SkipOffer, SkipTarget, skip_offer, window_now};
    use crate::host::Turn;

    const WINDOWS: [(f64, f64); 5] = [
        (390.0, 844.0),
        (768.0, 899.0),
        (1280.0, 899.0),
        (1440.0, 900.0),
        (1920.0, 899.0),
    ];

    fn sample_play() -> PlayView {
        PlayView {
            state: PlayState::Playing,
            title: TitleKey::new(TitleKind::Tv, 42).expect("valid title key"),
            episode: Some(EpisodeRef {
                season: 1,
                episode: 2,
            }),
            attempt: Some("a1".to_owned()),
            windows: vec![
                TimeWindow {
                    kind: WindowKind::AgeCard,
                    start_ms: 0,
                    end_ms: 4_000,
                    seek_to_ms: None,
                    text: Some("16+".to_owned()),
                },
                TimeWindow {
                    kind: WindowKind::Recap,
                    start_ms: 5_000,
                    end_ms: 25_000,
                    seek_to_ms: None,
                    text: None,
                },
                TimeWindow {
                    kind: WindowKind::Intro,
                    start_ms: 30_000,
                    end_ms: 90_000,
                    seek_to_ms: Some(92_000),
                    text: None,
                },
                TimeWindow {
                    kind: WindowKind::Credits,
                    start_ms: 1_200_000,
                    end_ms: 1_260_000,
                    seek_to_ms: None,
                    text: None,
                },
            ],
            next_episode: Some(EpisodeRef {
                season: 1,
                episode: 3,
            }),
            still_asking: false,
            download_play_id: None,
            rate_percent: None,
            subtitles: None,
            active_subtitle_file: None,
        }
    }

    fn watching(play: PlayView) -> Surface {
        let mut surface = Surface::new();
        route(&mut surface, Target::Watch);
        let mut turn = Turn::default();
        turn.views.push(View {
            play: Some(play),
            ..View::default()
        });
        surface.apply(&turn);
        assert_eq!(surface.face(), Face::Watch);
        surface
    }

    #[test]
    fn window_now_matches_half_open_bounds_and_requested_kinds() {
        let play = sample_play();
        assert_eq!(
            window_now(
                &play.windows,
                4_999,
                &[WindowKind::Recap, WindowKind::Intro]
            ),
            None
        );
        assert_eq!(
            window_now(
                &play.windows,
                5_000,
                &[WindowKind::Recap, WindowKind::Intro]
            )
            .map(|window| window.kind),
            Some(WindowKind::Recap)
        );
        // End boundary is exclusive (`start_ms..end_ms`).
        assert_eq!(
            window_now(
                &play.windows,
                25_000,
                &[WindowKind::Recap, WindowKind::Intro]
            ),
            None
        );
        assert_eq!(
            window_now(&play.windows, 30_000, &[WindowKind::Intro]).map(|window| window.kind),
            Some(WindowKind::Intro)
        );
    }

    #[test]
    fn skip_window_visibility_and_seek_behavior_across_recap_intro_and_credits() {
        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut surface = watching(sample_play());

        // Before recap starts (and inside age card): age card is drawn, no skip pill is visible.
        // (The transport bar's icon-only Next Episode button is present whenever `next_episode`
        // exists, while the white "Next Episode" text pill appears only inside credits.)
        surface.at(2_000);
        assert_eq!(
            surface
                .window_now(&[WindowKind::AgeCard])
                .and_then(|w| w.text.as_deref()),
            Some("16+")
        );
        assert_eq!(
            surface.window_now(&[WindowKind::Intro, WindowKind::Recap]),
            None
        );
        let scene = surface.draw(window);
        assert!(scene.says("16+"));
        assert!(!scene.says(&book["player.skip_recap"]));
        assert!(!scene.says(&book["player.skip_intro"]));
        assert!(
            !scene
                .parts
                .iter()
                .any(|part| part.text() == Some(book["player.next"].as_str())),
            "credits Next Episode pill must not draw before credits"
        );

        // Inside recap (`5_000..25_000`, `seek_to_ms: None`): shows "Skip Recap" and seeks to `end_ms`.
        surface.at(5_000);
        let scene = surface.draw(window);
        assert!(scene.says(&book["player.skip_recap"]));
        assert!(!scene.says(&book["player.skip_intro"]));
        let asks = surface.press(window, &book["player.skip_recap"]);
        assert_eq!(asks, vec![Ask::Act(Action::Seek { to_ms: 25_000 })]);

        // At exact end of recap (`25_000`): skip pill disappears.
        surface.at(25_000);
        let scene = surface.draw(window);
        assert!(!scene.says(&book["player.skip_recap"]));
        assert!(!scene.says(&book["player.skip_intro"]));

        // Inside intro (`30_000..90_000`, `seek_to_ms: Some(92_000)`): shows "Skip Intro" and seeks to `seek_to_ms`.
        for (wide, high) in WINDOWS {
            let win = Window::new(wide, high);
            surface.at(45_000);
            let scene = surface.draw(win);
            assert!(scene.says(&book["player.skip_intro"]), "at {wide}");
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
            let asks = surface.press(win, &book["player.skip_intro"]);
            assert_eq!(
                asks,
                vec![Ask::Act(Action::Seek { to_ms: 92_000 })],
                "at {wide}"
            );
        }

        // Inside credits with `next_episode`: shows "Next Episode" and navigates to `/watch/tv/42/1/3`.
        surface.at(1_210_000);
        let scene = surface.draw(window);
        assert!(scene.says(&book["player.next"]));
        let asks = surface.press(window, &book["player.next"]);
        assert_eq!(asks, vec![Ask::Go("/watch/tv/42/1/3".to_owned())]);
    }

    #[test]
    fn age_card_draws_maturity_ticket_and_preserves_server_tone() {
        use contract::screen::{AgeMark, AgeTone, TitleDetail};

        let window = Window::new(1440.0, 900.0);
        let play = sample_play();
        let mut surface = watching(play.clone());
        surface.at(2_000);

        // Without TitleDetail yet, the age-card window still draws a 16 px cinema ticket at (28, 96).
        let scene = surface.draw(window);
        let tickets: Vec<_> = scene
            .parts
            .iter()
            .filter_map(|part| match &part.mark {
                Mark::Ticket(ticket) => Some((part.rect, ticket)),
                _ => None,
            })
            .collect();
        assert_eq!(
            tickets.len(),
            1,
            "start of play must draw a maturity ticket"
        );
        let (rect, ticket) = tickets[0];
        assert_eq!(ticket.label, "16+");
        assert_eq!(ticket.tone, AgeTone::Red);
        assert!((ticket.size - 16.0).abs() < 0.01);
        assert!((rect.x - 28.0).abs() < 0.01);
        assert!((rect.y - 96.0).abs() < 0.01);
        assert!(
            !scene
                .parts
                .iter()
                .any(|part| matches!(part.mark, Mark::Plate)
                    && part.ink == Ink::Accent
                    && (part.rect.wide - 6.0).abs() < 0.1),
            "old 6 px accent bar must not be drawn"
        );

        // With a different title's detail loaded, its rating is never borrowed.
        let other_title = TitleKey::new(TitleKind::Movie, 999).expect("valid title key");
        surface.detail = Some(TitleDetail {
            title: other_title,
            name: String::from("Other"),
            year: Some(2026),
            overview: None,
            age: Some(AgeMark {
                label: String::from("U"),
                tone: AgeTone::Green,
            }),
            genres: Vec::new(),
            cast: Vec::new(),
            made_by: Vec::new(),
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
        let scene = surface.draw(window);
        let label = scene.parts.iter().find_map(|part| match &part.mark {
            Mark::Ticket(ticket) => Some(ticket.label.as_str()),
            _ => None,
        });
        assert_eq!(label, Some("16+"));

        // With matching TitleDetail, the server's exact tone is preserved (never re-ranked).
        surface.detail = Some(TitleDetail {
            title: play.title,
            name: String::from("Signal"),
            year: Some(2026),
            overview: None,
            age: Some(AgeMark {
                label: String::from("16+"),
                tone: AgeTone::Pink,
            }),
            genres: Vec::new(),
            cast: Vec::new(),
            made_by: Vec::new(),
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
        let scene = surface.draw(window);
        let tone = scene.parts.iter().find_map(|part| match &part.mark {
            Mark::Ticket(ticket) => Some(ticket.tone),
            _ => None,
        });
        assert_eq!(tone, Some(AgeTone::Pink));

        // After the age-card window ends, the ticket disappears.
        surface.at(4_000);
        let scene = surface.draw(window);
        assert!(
            !scene
                .parts
                .iter()
                .any(|part| matches!(part.mark, Mark::Ticket(_)))
        );
    }

    #[test]
    fn credits_without_next_episode_and_failed_play_hide_skip_controls() {
        let book = english();
        let window = Window::new(1440.0, 900.0);

        let mut finale = sample_play();
        finale.next_episode = None;
        assert_eq!(skip_offer(&finale, 1_210_000), None);
        let mut surface = watching(finale);
        surface.at(1_210_000);
        assert!(!surface.draw(window).says(&book["player.next"]));

        let mut failed = sample_play();
        failed.state = PlayState::Failed;
        assert_eq!(
            skip_offer(&failed, 45_000),
            None,
            "failed play must not offer skip"
        );
        let mut failed_surface = watching(failed);
        failed_surface.at(45_000);
        let scene = failed_surface.draw(window);
        assert!(scene.says(&book["error.no_source"]));
        assert!(!scene.says(&book["player.skip_intro"]));
        assert_eq!(
            SkipOffer {
                label: "player.skip_intro",
                target: SkipTarget::Seek(92_000),
            }
            .target
            .ask(),
            Ask::Act(Action::Seek { to_ms: 92_000 })
        );
    }

    /// A paused title left alone says what it is, and any touch gives the controls back without
    /// doing anything else.
    #[test]
    fn a_paused_title_left_alone_shows_what_is_paused() {
        let window = Window::new(1440.0, 900.0);
        let book = english();
        let mut play = sample_play();
        play.state = PlayState::Paused;
        let mut surface = watching(play.clone());
        let paused = &book["player.paused"];
        let now = Instant::now();
        surface.tick(now);
        assert!(!surface.draw(window).says(paused), "up too soon");
        surface.tick(now + PAUSE_SCREEN_IDLE + Duration::from_secs(1));
        let scene = surface.draw(window);
        for words in [
            book["player.watching"].clone(),
            paused.clone(),
            book["title.season.number"].replace("{n}", "1"),
            book["title.episode"].replace("{n}", "2"),
        ] {
            assert!(scene.says(&words), "{words}");
        }
        assert!(surface.click(window, 720.0, 450.0).is_empty());
        assert!(
            !surface.draw(window).says(paused),
            "a touch did not take it down"
        );

        // Playing on takes it down, and it never comes up over a title that plays.
        surface.tick(Instant::now() + PAUSE_SCREEN_IDLE + Duration::from_secs(1));
        play.state = PlayState::Playing;
        let mut turn = Turn::default();
        turn.views.push(View {
            play: Some(play),
            ..View::default()
        });
        surface.apply(&turn);
        surface.tick(Instant::now() + PAUSE_SCREEN_IDLE * 3);
        assert!(!surface.draw(window).says(paused));
    }

    /// The card says the reason the server gave, once.
    #[test]
    fn a_title_that_does_not_play_gives_the_server_s_reason_once() {
        let window = Window::new(1440.0, 900.0);
        let book = english();
        let mut play = sample_play();
        play.state = PlayState::Failed;
        let mut surface = watching(play);
        let mut turn = Turn::default();
        turn.notices.push(contract::error::Notice {
            label: "notice.off.playback".to_owned(),
            text: String::new(),
            action_label: None,
            action_address: None,
        });
        surface.apply(&turn);
        let scene = surface.draw(window);
        let reason = &book["notice.off.playback"];
        assert_eq!(
            scene.words().iter().filter(|said| *said == reason).count(),
            1
        );
        assert!(!scene.says(&book["error.no_source"]));
    }

    #[test]
    fn every_label_this_player_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "common.play",
            "error.no_source",
            "player.audio",
            "player.audio_subtitles",
            "player.back",
            "player.back_10",
            "player.download",
            "player.download_failed",
            "player.downloaded",
            "player.downloading",
            "player.forward_10",
            "player.live",
            "player.next",
            "player.next_subtitle",
            "player.paused",
            "player.restart",
            "player.skip_intro",
            "player.skip_recap",
            "player.speed",
            "player.still",
            "player.watching",
            "player.still.no",
            "player.still.yes",
            "player.subtitles",
            "player.subtitles_off",
            "problem.retry",
            "say.pause",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    #[test]
    fn vod_movie_at_startup_before_duration_arrives_is_not_misclassified_as_live() {
        let mut movie = sample_play();
        movie.title = TitleKey::new(TitleKind::Movie, 77).expect("movie");
        movie.episode = None;
        movie.windows.clear();
        let surface = watching(movie);
        let scene = surface.draw(Window::new(1440.0, 900.0));
        assert!(
            !scene.says("LIVE"),
            "VOD movie before duration_ms arrives must never show LIVE badge"
        );
    }

    /// What has played is the red the rest of the app marks progress with, and it ends where the
    /// film is.
    #[test]
    fn the_scrubber_marks_what_has_played_in_the_accent_ink() {
        let mut surface = watching(sample_play());
        surface.clock(25_000, 100_000);
        let scene = surface.draw(Window::new(1280.0, 800.0));
        let line = |ink: Ink| {
            scene
                .parts
                .iter()
                .find(|part| part.mark == Mark::Plate && part.ink == ink && part.rect.high == 3.0)
                .expect("a line")
                .rect
        };
        let (whole, played) = (line(Ink::Text), line(Ink::Accent));
        assert!((played.wide / whole.wide - 0.25).abs() < 0.001);
        assert!(scene.parts.iter().any(|part| part.ink == Ink::Accent
            && part.rect.high == 14.0
            && (part.rect.x + 7.0 - played.right()).abs() < 0.001));
    }

    #[test]
    fn speed_panel_opens_selects_rate_and_closes_on_escape() {
        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut surface = watching(sample_play());
        surface.clock(10_000, 120_000);
        assert!(surface.press(window, &book["player.speed"]).is_empty());
        let open = surface.draw(window);
        assert!(open.says("1.5×"));
        assert_eq!(
            surface.press(window, "1.5×"),
            vec![Ask::Act(Action::SetRate { percent: 150 })]
        );
        assert!(!surface.draw(window).says("1.5×"));
    }

    #[test]
    fn live_stream_guard_suppresses_seek_skip_speed_and_shows_live_badge() {
        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut live_play = sample_play();
        live_play.windows.retain(|w| w.kind == WindowKind::AgeCard);
        let mut surface = watching(live_play);
        surface.clock(25_000, 0);

        let scene = surface.draw(window);
        assert!(scene.says("LIVE"), "live stream must display LIVE badge");
        assert!(!scene.says(&book["player.back_10"]));
        assert!(!scene.says(&book["player.forward_10"]));
        assert!(!scene.says(&book["player.restart"]));
        assert!(!scene.says("1×"));
        assert!(scene.outside().is_empty());

        // Keyboard seek arrows are suppressed on live streams; pause and stop still work.
        assert!(surface.key("ArrowLeft").is_empty());
        assert!(surface.key("ArrowRight").is_empty());
        assert_eq!(surface.key(" "), vec![Ask::Act(Action::Pause)]);
        assert_eq!(surface.key("Escape"), vec![Ask::Act(Action::Stop)]);
    }

    #[test]
    fn watch_download_button_requests_grant_and_emits_save_download() {
        use crate::host::Reply;
        use crate::surfaces::reading::on_the_wire;
        use contract::core_msg::{HttpMethod, SessionState, SessionView};
        use contract::play::DownloadGrant;

        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut play = sample_play();
        play.download_play_id = Some("play-dl-7".to_owned());
        let mut surface = watching(play);
        surface.set_download_scope_prefix("https://srv.example");
        let mut sess_turn = Turn::default();
        sess_turn.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some("p-1".to_owned()),
                scope: Some("p-1".to_owned()),
                ended: None,
            }),
            ..View::default()
        });
        let _ = surface.apply(&sess_turn);
        surface.clock(12_000, 120_000);

        let scene = surface.draw(window);
        assert!(scene.says(&book["player.download"]));
        let req_asks = surface.press(window, &book["player.download"]);
        let grant_id = req_asks
            .iter()
            .find_map(|a| match a {
                Ask::Request {
                    id,
                    method: HttpMethod::Post,
                    path,
                    ..
                } if path == "/v1/play/play-dl-7/download" => Some(id.clone()),
                _ => None,
            })
            .expect("Watch Download button must POST /v1/play/{id}/download");

        let mut grant_reply = Turn::default();
        grant_reply.replies.push(Reply {
            request: grant_id,
            status: 200,
            elapsed_ms: 10,
            body: on_the_wire::<DownloadGrant>(
                r#"{
                    "title": "tv:42",
                    "episode": {"season": 1, "episode": 2},
                    "profile_id": "p-1",
                    "url": "https://cdn.example/ep2.mp4",
                    "total_bytes": 1024,
                    "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "expires_at_ms": 9999999999999
                }"#,
            ),
        });
        let save_asks = surface.apply(&grant_reply);
        assert!(
            save_asks.iter().any(|a| matches!(
                a,
                Ask::SaveDownload { scope, grant, .. }
                    if scope == "https://srv.example/p-1" && grant.profile_id == "p-1"
            )),
            "Valid DownloadGrant reply must emit Ask::SaveDownload: {save_asks:?}"
        );
    }

    #[test]
    fn watch_expands_raw_iso_subtitle_codes_and_renders_fetched_sidecar_cues() {
        use crate::host::Reply;
        use crate::surfaces::reading::on_the_wire;
        use contract::play::{SubtitleBody, SubtitleFile, SubtitleLanguage, SubtitleList};

        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut play = sample_play();
        play.subtitles = Some(SubtitleList {
            languages: vec![
                SubtitleLanguage {
                    lang: "ar".to_owned(),
                    label: "ar".to_owned(),
                    files: vec![SubtitleFile {
                        id: "ar-1".to_owned(),
                        hearing_impaired: false,
                    }],
                },
                SubtitleLanguage {
                    lang: "es".to_owned(),
                    label: "spa".to_owned(),
                    files: vec![
                        SubtitleFile {
                            id: "es-bad".to_owned(),
                            hearing_impaired: false,
                        },
                        SubtitleFile {
                            id: "es-good".to_owned(),
                            hearing_impaired: false,
                        },
                    ],
                },
            ],
        });
        play.active_subtitle_file = Some("es-bad".to_owned());

        let mut surface = Surface::new();
        route(&mut surface, Target::Watch);
        let mut turn = Turn::default();
        turn.views.push(View {
            play: Some(play.clone()),
            ..View::default()
        });
        let asks = surface.apply(&turn);
        assert!(
            asks.iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/subtitles/es-bad")),
            "Surface must fetch active sidecar subtitle file: {asks:?}"
        );

        // HTTP 422 on unusable first candidate automatically asks Core for NextSubtitleFile.
        let mut bad_reply = Turn::default();
        bad_reply.replies.push(Reply {
            request: "surface.subtitle:es-bad".to_owned(),
            status: 422,
            elapsed_ms: 10,
            body: Vec::new(),
        });
        assert_eq!(
            surface.apply(&bad_reply),
            vec![Ask::Act(Action::NextSubtitleFile)]
        );

        // Core advances to `es-good`, whose cues arrive and render at `position_ms`.
        play.active_subtitle_file = Some("es-good".to_owned());
        let mut next_turn = Turn::default();
        next_turn.views.push(View {
            play: Some(play),
            ..View::default()
        });
        let _ = surface.apply(&next_turn);
        let mut cue_reply = Turn::default();
        cue_reply.replies.push(Reply {
            request: "surface.subtitle:es-good".to_owned(),
            status: 200,
            elapsed_ms: 10,
            body: on_the_wire::<SubtitleBody>(
                r#"{"cues":[{"start_ms":1000,"end_ms":4000,"text":"¡Hola desde el reproductor!"}],"last_end_ms":4000}"#,
            ),
        });
        let _ = surface.apply(&cue_reply);
        surface.clock(2_500, 60_000);

        // Active sidecar cue renders cleanly when the tracks panel is closed.
        let closed_scene = surface.draw(window);
        assert!(closed_scene.says("¡Hola desde el reproductor!"));

        // Open Audio & Subtitles overlay panel via the Subtitles toggle pill.
        let _ = surface.press(window, "Audio & Subtitles");
        let scene = surface.draw(window);
        // Raw codes `"ar"` and `"spa"` expand to readable native names, `"Off"` row appears,
        // default Audio column is populated, and the subtitle caption hides to prevent collision.
        assert!(scene.says("العربية"));
        assert!(scene.says("Español"));
        assert!(scene.says(&book["player.subtitles_off"]));
        assert!(scene.says(&book["language.name"]));
        assert!(!scene.says("¡Hola desde el reproductor!"));
    }

    #[test]
    fn watch_surface_exposes_retry_tracks_restart_and_keyboard_shortcuts() {
        use contract::driver::Track;

        let book = english();
        let window = Window::new(1440.0, 900.0);

        // Failed state offers Retry with Action::Play.
        let mut failed = sample_play();
        failed.state = PlayState::Failed;
        let mut surface = watching(failed);
        let scene = surface.draw(window);
        assert!(scene.says(&book["problem.retry"]));
        let asks = surface.press(window, &book["problem.retry"]);
        assert_eq!(
            asks,
            vec![Ask::Act(Action::Play {
                title: TitleKey::new(TitleKind::Tv, 42).expect("valid"),
                episode: Some(EpisodeRef {
                    season: 1,
                    episode: 2
                }),
            })]
        );

        // Active playback supports keyboard shortcuts, Start Over, and audio/subtitle track pills.
        let mut active = watching(sample_play());
        active.clock(30_000, 120_000);
        active.tracks(
            vec![
                Track {
                    id: "1".to_owned(),
                    lang: Some("en".to_owned()),
                    label: Some("English Audio".to_owned()),
                    selected: true,
                },
                Track {
                    id: "2".to_owned(),
                    lang: Some("fr".to_owned()),
                    label: Some("French Audio".to_owned()),
                    selected: false,
                },
            ],
            vec![Track {
                id: "s1".to_owned(),
                lang: Some("en".to_owned()),
                label: Some("English CC".to_owned()),
                selected: false,
            }],
        );
        let _ = active.press(window, "Audio & Subtitles");
        let scene = active.draw(window);
        assert!(scene.says(&book["player.restart"]));
        assert!(scene.says("English CC"));
        assert!(scene.says("French Audio"));
        // Escape closes the open Audio & Subtitles overlay first without stopping playback.
        assert_eq!(active.key("Escape"), Vec::new());
        assert!(!active.draw(window).says("French Audio"));
        // Reopen and pick a subtitle track: picking dismisses the overlay so Escape stops play.
        let _ = active.press(window, "Audio & Subtitles");
        assert_eq!(
            active.press(window, "English CC"),
            vec![Ask::Act(Action::SelectText {
                track: Some("s1".to_owned()),
            })]
        );
        assert_eq!(
            active.key("ArrowLeft"),
            vec![Ask::Act(Action::Seek { to_ms: 20_000 })]
        );
        assert_eq!(
            active.key("ArrowRight"),
            vec![Ask::Act(Action::Seek { to_ms: 40_000 })]
        );
        assert_eq!(active.key(" "), vec![Ask::Act(Action::Pause)]);
        assert_eq!(active.key("k"), vec![Ask::Act(Action::Pause)]);
        assert_eq!(
            active.key("j"),
            vec![Ask::Act(Action::Seek { to_ms: 20_000 })]
        );
        assert_eq!(
            active.key("l"),
            vec![Ask::Act(Action::Seek { to_ms: 40_000 })]
        );
        assert_eq!(active.key("m"), vec![Ask::Volume(0)]);
        assert_eq!(active.key("m"), vec![Ask::Volume(100)]);
        assert_eq!(active.key("ArrowDown"), vec![Ask::Volume(90)]);
        assert_eq!(active.key("ArrowUp"), vec![Ask::Volume(100)]);
        assert_eq!(
            active.press(window, &book["player.next"]),
            vec![Ask::Go("/watch/tv/42/1/3".to_owned())]
        );
        assert_eq!(active.key("Escape"), vec![Ask::Act(Action::Stop)]);
    }

    #[test]
    fn failed_play_offers_report_a_problem_only_when_signed_in_and_sends_play_detail() {
        use crate::host::WIRE;
        use contract::core_msg::{SessionState, SessionView};
        use contract::play::Report;

        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut failed = sample_play();
        failed.state = PlayState::Failed;

        // Signed out: "Report a problem" is not offered.
        let mut visitor = watching(failed.clone());
        let mut out_turn = Turn::default();
        out_turn.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedOut,
                user_id: None,
                email: None,
                expires_at_ms: None,
                profile: None,
                scope: None,
                ended: None,
            }),
            ..View::default()
        });
        visitor.apply(&out_turn);
        assert!(!visitor.draw(window).says(&book["report.problem"]));

        // Signed in: failed card offers "Report a problem", opens card, and sends play moment.
        let mut member = watching(failed);
        member.at(42_000);
        let mut in_turn = Turn::default();
        in_turn.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: None,
                email: None,
                expires_at_ms: None,
                profile: None,
                scope: None,
                ended: None,
            }),
            ..View::default()
        });
        member.apply(&in_turn);
        let scene = member.draw(window);
        assert!(scene.says(&book["report.problem"]));
        let _ = member.press(window, &book["report.problem"]);
        assert!(member.draw(window).says(&book["settings.playback"]));
        // Keys while report card is up do not control playback, and Escape closes the card.
        assert!(member.key(" ").is_empty());
        let asks = member.press(window, &book["common.done"]);
        let [Ask::Request { path, body, .. }] = asks.as_slice() else {
            panic!("expected one report request, got {asks:?}");
        };
        assert_eq!(path, "/v1/reports");
        let sent: Report = WIRE
            .read(&body.as_ref().expect("report body").0)
            .expect("decoded report");
        assert_eq!(sent.code, "viewer_playback");
        assert_eq!(
            sent.detail.as_deref(),
            Some("title=tv:42 episode=1x2 at_ms=42000 state=failed")
        );
        assert!(member.key("Escape").is_empty());
        assert!(!member.draw(window).says(&book["settings.playback"]));
    }

    #[test]
    fn arabic_player_keeps_film_time_left_to_right_and_text_panels_right_to_left() {
        use contract::driver::Track;
        use contract::hello::{Strings, TextDirection};
        use contract::play::{SubtitleFile, SubtitleLanguage, SubtitleList};
        use contract::screen::TitleDetail;
        use std::collections::BTreeMap;

        let ar_book: BTreeMap<String, String> =
            serde_json::from_str(&super::super::reading::source("strings/ar.json"))
                .expect("strings/ar.json reads");
        let window = Window::new(1440.0, 900.0);

        let mut play = sample_play();
        play.subtitles = Some(SubtitleList {
            languages: vec![SubtitleLanguage {
                lang: "ar".to_owned(),
                label: "العربية".to_owned(),
                files: vec![SubtitleFile {
                    id: "sub-ar".to_owned(),
                    hearing_impaired: false,
                }],
            }],
        });

        let mut surface = watching(play);
        let mut lang_turn = Turn::default();
        lang_turn.replies.push(crate::host::Reply {
            request: super::super::WORDS.to_owned(),
            status: 200,
            elapsed_ms: 1,
            body: crate::host::WIRE
                .write(&Strings {
                    lang: "ar".to_owned(),
                    dir: TextDirection::Rtl,
                    texts: ar_book.clone(),
                })
                .expect("encoded strings")
                .0,
        });
        surface.apply(&lang_turn);
        assert!(surface.is_rtl());

        surface.audio_tracks = vec![Track {
            id: "a1".to_owned(),
            lang: Some("ar".to_owned()),
            label: Some("العربية".to_owned()),
            selected: true,
        }];
        let title_key = TitleKey::new(TitleKind::Tv, 42).expect("valid");
        surface.facts.insert(
            title_key,
            TitleDetail {
                title: title_key,
                name: "ميناء الشمال".to_owned(),
                year: Some(2026),
                overview: Some("قصة قصيرة للتحقق من الاتجاه.".to_owned()),
                age: None,
                genres: Vec::new(),
                cast: Vec::new(),
                made_by: Vec::new(),
                images: Vec::new(),
                seasons: Vec::new(),
                runtime_min: None,
                in_list: false,
                available_from: None,
                reminder_set: false,
                rating: None,
                resume: None,
                more_like_this: Vec::new(),
            },
        );
        surface.duration_ms = 100_000;
        surface.at(25_000);

        let scene = surface.draw(window);
        assert!(scene.rtl);

        // 1. Scrubber bar runs left to right: track fill starts at physical left, knob is at 25%.
        let track = scene
            .parts
            .iter()
            .find(|p| {
                matches!(p.mark, Mark::Plate)
                    && p.ink == Ink::Text
                    && (p.rect.high - 3.0).abs() < 0.01
            })
            .expect("scrubber track");
        let fill = scene
            .parts
            .iter()
            .find(|p| {
                matches!(p.mark, Mark::Plate)
                    && p.ink == Ink::Accent
                    && (p.rect.high - 3.0).abs() < 0.01
            })
            .expect("scrubber accent fill");
        let knob = scene
            .parts
            .iter()
            .find(|p| {
                matches!(p.mark, Mark::Plate)
                    && p.ink == Ink::Accent
                    && (p.rect.high - 14.0).abs() < 0.01
            })
            .expect("scrubber accent knob");
        assert!(
            (fill.rect.x - track.rect.x).abs() < 1.0,
            "Arabic scrubber fill must start at left of track: fill.x={} track.x={}",
            fill.rect.x,
            track.rect.x
        );
        assert!(
            knob.rect.x < track.rect.x + track.rect.wide * 0.5,
            "Arabic scrubber 25% knob must be in left half: knob.x={} mid={}",
            knob.rect.x,
            track.rect.x + track.rect.wide * 0.5
        );

        // 2. Click position on scrubber agrees with bar and ArrowLeft/ArrowRight keys.
        let click_25 = surface.click(
            window,
            track.rect.x + track.rect.wide * 0.25,
            track.rect.y + 1.5,
        );
        assert_eq!(click_25, vec![Ask::Act(Action::Seek { to_ms: 25_000 })]);
        let click_75 = surface.click(
            window,
            track.rect.x + track.rect.wide * 0.75,
            track.rect.y + 1.5,
        );
        assert_eq!(click_75, vec![Ask::Act(Action::Seek { to_ms: 75_000 })]);
        assert_eq!(
            surface.key("ArrowLeft"),
            vec![Ask::Act(Action::Seek { to_ms: 15_000 })]
        );
        assert_eq!(
            surface.key("ArrowRight"),
            vec![Ask::Act(Action::Seek { to_ms: 35_000 })]
        );

        // 3. Transport seek buttons and volume zones run left to right.
        let find_x = |label: &str| {
            scene
                .parts
                .iter()
                .find(|p| p.says == label)
                .unwrap_or_else(|| panic!("missing part saying {label:?}"))
                .rect
                .x
        };
        let play_x = find_x(&ar_book["say.pause"]);
        let back10_x = find_x(&ar_book["player.back_10"]);
        let fwd10_x = find_x(&ar_book["player.forward_10"]);
        let mute_x = find_x(&ar_book["player.audio"]);
        let vol_20_x = scene
            .parts
            .iter()
            .find(|p| {
                p.touch
                    == Some(super::Touch::Does(Ask::Local(super::LocalMove::SoundAt(
                        20,
                    ))))
            })
            .expect("volume 20%")
            .rect
            .x;
        let vol_100_x = scene
            .parts
            .iter()
            .find(|p| {
                p.touch
                    == Some(super::Touch::Does(Ask::Local(super::LocalMove::SoundAt(
                        100,
                    ))))
            })
            .expect("volume 100%")
            .rect
            .x;
        assert!(
            play_x < back10_x
                && back10_x < fwd10_x
                && fwd10_x < mute_x
                && mute_x < vol_20_x
                && vol_20_x < vol_100_x,
            "transport must stay LTR: play={play_x} back10={back10_x} fwd10={fwd10_x} mute={mute_x} vol20={vol_20_x} vol100={vol_100_x}"
        );

        // 4. Speed panel runs 0.5x -> 2x left to right, anchored above the right-side speed button.
        surface.speed_panel_open = true;
        let speed_scene = surface.draw(window);
        let slow_x = speed_scene
            .parts
            .iter()
            .find(|p| {
                p.touch
                    == Some(super::Touch::Does(Ask::Act(Action::SetRate {
                        percent: 50,
                    })))
            })
            .expect("0.5x stop")
            .rect
            .x;
        let fast_x = speed_scene
            .parts
            .iter()
            .find(|p| {
                p.touch
                    == Some(super::Touch::Does(Ask::Act(Action::SetRate {
                        percent: 200,
                    })))
            })
            .expect("2x stop")
            .rect
            .x;
        assert!(
            slow_x < fast_x && slow_x > window.wide * 0.5,
            "speed stops must run LTR on right side: slow={slow_x} fast={fast_x}"
        );
        surface.speed_panel_open = false;

        // 5. Text panels stay right to left: tracks panel puts Audio column right of Subtitles,
        //    and pause screen puts title block on the right with "Paused" at bottom-left.
        surface.tracks_panel_open = true;
        let tracks_scene = surface.draw(window);
        let audio_head_x = tracks_scene
            .parts
            .iter()
            .find(|p| p.text() == Some(ar_book["player.audio"].as_str()))
            .expect("Audio heading")
            .rect
            .x;
        let subs_head_x = tracks_scene
            .parts
            .iter()
            .find(|p| p.text() == Some(ar_book["player.subtitles"].as_str()))
            .expect("Subtitles heading")
            .rect
            .x;
        assert!(
            audio_head_x > subs_head_x && subs_head_x > window.wide * 0.5,
            "tracks panel must keep RTL column order above Subtitles button: audio={audio_head_x} subs={subs_head_x}"
        );
        surface.tracks_panel_open = false;

        surface.pause.up = true;
        let pause_scene = surface.draw(window);
        let watching_x = pause_scene
            .parts
            .iter()
            .find(|p| p.text() == Some(ar_book["player.watching"].as_str()))
            .expect("You're watching")
            .rect
            .x;
        let paused_x = pause_scene
            .parts
            .iter()
            .find(|p| p.text() == Some(ar_book["player.paused"].as_str()))
            .expect("Paused")
            .rect
            .x;
        assert!(
            watching_x > window.wide * 0.5 && paused_x < window.wide * 0.5,
            "pause text panel must stay RTL: watching={watching_x} paused={paused_x}"
        );
    }

    #[test]
    fn watch_popovers_and_modals_trap_focus_and_block_playback_shortcuts() {
        use contract::play::{SubtitleFile, SubtitleLanguage, SubtitleList};

        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut play = sample_play();
        play.subtitles = Some(SubtitleList {
            languages: vec![SubtitleLanguage {
                lang: "en".to_owned(),
                label: "English".to_owned(),
                files: vec![SubtitleFile {
                    id: "sub-en".to_owned(),
                    hearing_impaired: false,
                }],
            }],
        });

        let mut surface = watching(play);
        surface.duration_ms = 100_000;
        surface.at(30_000);
        surface.last_window.set(window);

        // 1. Speed popover traps Tab focus, closes on outside click, and blocks seek keys behind it.
        surface.speed_panel_open = true;
        let speed_scene = surface.draw(window);
        let reachable_says: Vec<&str> = speed_scene
            .parts
            .iter()
            .filter(|p| p.reachable())
            .map(|p| p.says.as_str())
            .collect();
        assert!(
            !reachable_says.contains(&book["player.back"].as_str())
                && !reachable_says.contains(&book["say.pause"].as_str()),
            "speed panel must trap focus away from player bar: {reachable_says:?}"
        );
        assert!(
            surface.key("ArrowRight").is_empty(),
            "ArrowRight inside speed panel must not seek playback behind it"
        );
        assert!(
            surface.key(" ").is_empty(),
            "Space inside speed panel must not toggle playback behind it"
        );
        let _ = surface.click(window, 10.0, 10.0);
        assert!(
            !surface.speed_panel_open,
            "clicking outside must close speed panel"
        );

        // 2. Tracks popover traps Tab focus, closes on outside click, and blocks volume keys behind it.
        surface.tracks_panel_open = true;
        let tracks_scene = surface.draw(window);
        let tracks_reachable: Vec<&str> = tracks_scene
            .parts
            .iter()
            .filter(|p| p.reachable())
            .map(|p| p.says.as_str())
            .collect();
        assert!(
            !tracks_reachable.contains(&book["player.back"].as_str())
                && !tracks_reachable.contains(&book["say.pause"].as_str()),
            "tracks panel must trap focus away from player bar: {tracks_reachable:?}"
        );
        assert!(
            surface.key("ArrowDown").is_empty(),
            "ArrowDown inside tracks panel must not change volume behind it"
        );
        let _ = surface.click(window, 10.0, 10.0);
        assert!(
            !surface.tracks_panel_open,
            "clicking outside must close tracks panel"
        );
    }

    #[test]
    fn live_badge_audio_subtitles_and_volume_use_localized_strings_and_digits() {
        use contract::play::{SubtitleFile, SubtitleLanguage, SubtitleList};

        let ar_book: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&crate::surfaces::reading::source("strings/ar.json")).expect("ar");
        let en_book = english();
        let window = Window::new(1440.0, 900.0);

        let mut play = sample_play();
        play.subtitles = Some(SubtitleList {
            languages: vec![SubtitleLanguage {
                lang: "ar".to_owned(),
                label: "العربية".to_owned(),
                files: vec![SubtitleFile {
                    id: "sub-ar".to_owned(),
                    hearing_impaired: false,
                }],
            }],
        });

        let mut surface = watching(play);
        surface.clock(25_000, 0);
        surface.lang = String::from("ar");
        surface.rtl = true;
        surface.digits = String::from("arab");
        surface.words = ar_book.clone();

        let ar_scene = surface.draw(window);
        assert!(
            ar_scene.says(&ar_book["player.live"]),
            "Arabic live badge must use player.live ({}), got {:?}",
            ar_book["player.live"],
            ar_scene.words()
        );
        assert!(
            !ar_scene.says("LIVE"),
            "Arabic live badge must not hardcode English LIVE"
        );
        assert!(
            ar_scene
                .parts
                .iter()
                .any(|p| p.says == ar_book["player.audio_subtitles"]),
            "Arabic subtitles button must use player.audio_subtitles ({})",
            ar_book["player.audio_subtitles"]
        );
        assert!(
            !ar_scene.parts.iter().any(|p| p.says.contains('&')),
            "Arabic subtitles button must not hardcode English &"
        );
        assert!(
            ar_scene.parts.iter().any(|p| p.says.contains("٢٠")),
            "Arabic volume zones must use Arabic-Indic digits"
        );

        // English keeps exact existing labels ("LIVE", "Audio & Subtitles", "Audio 20%").
        surface.lang = String::from("en");
        surface.rtl = false;
        surface.digits = String::from("latn");
        surface.words = en_book;
        let en_scene = surface.draw(window);
        assert!(en_scene.says("LIVE"));
        assert!(en_scene.parts.iter().any(|p| p.says == "Audio & Subtitles"));
        assert!(en_scene.parts.iter().any(|p| p.says == "Audio 20%"));
    }
}
